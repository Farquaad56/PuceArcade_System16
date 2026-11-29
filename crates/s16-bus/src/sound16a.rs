//! Carte son System 16A : Z80 + YM2151 + uPD7751 (échantillonnage).
//! spec: docs/spec/03-audio-16a.md

use s16_common::clock::{Tick, CLOCK_16A};
use s16_ym2151::clocked::ClockedYm2151;

use crate::sample_chip::SampleChip16A;
use crate::soundboard::SoundIo;

/// État sauvegardé de la carte (sans la ROM ; la puce d'échantillons est à part).
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Sound16AState {
    pub ym: ClockedYm2151,
    pub ram: Vec<u8>,
    latch: u8,
    nmi: bool,
    ack: bool,
    out: Vec<f32>,
    last_ct: u8,
}

/// Carte son System 16A complète.
pub struct Sound16A<S: SampleChip16A> {
    pub rom: Vec<u8>,
    pub ram: [u8; 0x800],
    pub ym: ClockedYm2151,
    pub sample: S,
    /// Latch de données son (lecture Z80).
    pub latch: u8,
    /// true = NMI demandée au Z80 (l'hôte : port C bit 7 du PPI à 0).
    pub nmi: bool,
    /// Acknowledge du latch par le Z80.
    pub ack: bool,
    /// Échantillons mixés accumulés.
    out: Vec<f32>,
    /// Dernière valeur CT transmise à la puce d'échantillons.
    last_ct: u8,
}

impl<S: SampleChip16A> Sound16A<S> {
    pub fn new(rom: Vec<u8>, sample: S) -> Self {
        let ym = ClockedYm2151::new();
        Self {
            rom,
            ram: [0; 0x800],
            ym,
            sample,
            latch: 0,
            nmi: false,
            ack: false,
            out: Vec::new(),
            last_ct: 0,
        }
    }

    /// Avancer la carte jusqu'à l'instant donné. Génère les échantillons YM et mixe avec le DAC.
    pub fn advance(&mut self, now: Tick) {
        let target = now / CLOCK_16A.ym; // horloges YM
        while self.ym.next_sample_clock() <= target {
            let sample_clock = self.ym.next_sample_clock();
            self.ym.advance_to(sample_clock);
            self.sample.advance_to(sample_clock * CLOCK_16A.ym);
            for s in self.ym.take_samples() {
                self.mix(s);
            }
        }
        self.ym.advance_to(target);
    }

    /// Mixage spec 03 : YM mono + DAC (Q-DAC), écrêté à [-1, 1].
    fn mix(&mut self, s: [i32; 2]) {
        let ym_mono = (s[0] + s[1]) as f32 / 32768.0 * 0.43;
        let dac_out = (i32::from(self.sample.dac()) - 128) as f32 / 128.0 * 0.4;
        self.out.push((ym_mono + dac_out).clamp(-1.0, 1.0));
    }

    /// Transmet la sortie CT du YM2151 quand elle change (la valeur 0 compte : reset du 7751).
    fn forward_ct(&mut self) {
        let ct = self.ym.ct();
        if ct != self.last_ct {
            self.last_ct = ct;
            self.sample.ym_ct(ct);
        }
    }

    /// Remise à zéro (RESET de la carte). La puce d'échantillons est conservée.
    pub fn reset(&mut self) {
        self.ym.reset();
        self.ram = [0; 0x800];
        self.latch = 0;
        self.nmi = false;
        self.ack = false;
        self.out.clear();
        self.sample.reset();
        self.last_ct = 0;
    }

    pub fn save_state(&self) -> Sound16AState {
        Sound16AState {
            ym: self.ym.clone(),
            ram: self.ram.to_vec(),
            latch: self.latch,
            nmi: self.nmi,
            ack: self.ack,
            out: self.out.clone(),
            last_ct: self.last_ct,
        }
    }

    /// Applique un état dont la taille de RAM a été vérifiée par l'appelant.
    pub fn load_state(&mut self, state: Sound16AState) {
        self.ym = state.ym;
        self.ram.copy_from_slice(&state.ram);
        self.latch = state.latch;
        self.nmi = state.nmi;
        self.ack = state.ack;
        self.out = state.out;
        self.last_ct = state.last_ct;
    }

    /// Récupérer tous les échantillons mixés accumulés et vider le tampon.
    pub fn take_audio(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.out)
    }

    /// Octet de la ROM ou de la RAM du Z80, sans effet de bord ; 0xFF ailleurs (latch compris).
    pub fn peek(&self, addr: u16) -> u8 {
        match addr {
            0x0000..=0x7FFF => self.rom.get(usize::from(addr)).copied().unwrap_or(0xFF),
            0xF800..=0xFFFF => self.ram[usize::from(addr - 0xF800)],
            _ => 0xFF,
        }
    }

    /// Lecture du latch par le Z80 (mémoire 0xE800 ou port 0xC0).
    fn read_latch(&mut self) -> u8 {
        // La lecture du latch met ack = true.
        self.ack = true;
        self.latch
    }

    /// Écriture de la commande 7751 par le Z80 (port 0x80).
    fn write_sample_command(&mut self, data: u8) {
        self.sample.command(data);
    }
}

impl<S: SampleChip16A> SoundIo for Sound16A<S> {
    fn mem_read(&mut self, addr: u16) -> u8 {
        match addr {
            0xE800 => self.read_latch(),
            _ => self.peek(addr),
        }
    }

    fn mem_write(&mut self, addr: u16, val: u8) {
        if (0xF800..=0xFFFF).contains(&addr) {
            self.ram[(addr - 0xF800) as usize] = val;
        }
    }

    fn io_read(&mut self, port: u16) -> u8 {
        match port & 0xC0 {
            0x00 => self.ym.read(port as u8),
            0xC0 => self.read_latch(),
            _ => 0xFF,
        }
    }

    fn io_write(&mut self, port: u16, val: u8) {
        match port & 0xC0 {
            0x00 => {
                self.ym.write(port as u8, val);
                self.forward_ct();
            }
            0x80 => self.write_sample_command(val),
            _ => {}
        }
    }

    fn nmi_line(&mut self) -> bool {
        self.nmi
    }

    fn int_line(&mut self) -> bool {
        false // INT non utilisée sur System 16A.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_chip::NullSample;

    fn make_sound() -> Sound16A<NullSample> {
        let rom = vec![0xFF; 0x8000];
        Sound16A::new(rom, NullSample::new())
    }

    #[test]
    fn latch_read_sets_ack_via_memory() {
        let mut sound = make_sound();
        sound.latch = 0xAB;
        sound.ack = false;

        // Lecture via mémoire 0xE800.
        let val = sound.mem_read(0xE800);
        assert_eq!(val, 0xAB);
        assert!(sound.ack);
    }

    #[test]
    fn latch_read_sets_ack_via_port() {
        let mut sound = make_sound();
        sound.latch = 0xCD;
        sound.ack = false;

        // Lecture via port 0xC0.
        let val = sound.io_read(0xC0);
        assert_eq!(val, 0xCD);
        assert!(sound.ack);
    }

    #[test]
    fn sample_command_received() {
        let mut sound = make_sound();

        // Écriture via port 0x80.
        sound.io_write(0x80, 0x42);
        assert_eq!(sound.sample.last_command, 0x42);
    }

    #[test]
    fn advance_produces_correct_sample_count() {
        let mut sound = make_sound();

        // Avancer de 1 seconde (7_860_000_000 ticks).
        // YM génère 62500 échantillons par seconde.
        sound.advance(7_860_000_000);
        let audio = sound.take_audio();

        // Tolérance ±1 pour les arrondis de division.
        assert!(
            audio.len() >= 62499 && audio.len() <= 62501,
            "got {}",
            audio.len()
        );
    }

    #[test]
    fn advance_produces_silence_after_reset() {
        let mut sound = make_sound();
        sound.ym.reset();

        sound.advance(7_860_000); // 1 seconde
        let audio = sound.take_audio();

        for s in &audio {
            assert_eq!(*s, 0.0);
        }
    }

    #[test]
    fn rom_read_returns_rom_data() {
        let mut rom = vec![0xFF; 0x8000];
        rom[0x1234] = 0xAB;
        let mut sound = Sound16A::new(rom, NullSample::new());

        assert_eq!(sound.mem_read(0x1234), 0xAB);
    }

    #[test]
    fn ram_write_and_read() {
        let mut sound = make_sound();

        sound.mem_write(0xF800, 0x5A);
        assert_eq!(sound.mem_read(0xF800), 0x5A);
    }

    #[test]
    fn unmapped_memory_returns_ff() {
        let mut sound = make_sound();
        assert_eq!(sound.mem_read(0x8000), 0xFF);
    }

    #[test]
    fn ym_port_routing() {
        let mut sound = make_sound();

        // Écriture YM via port 0x01.
        sound.io_write(0x01, 0x3E);
        // Lecture YM via port 0x01.
        let status = sound.io_read(0x01);
        assert_eq!(status & 0x80, 0x80); // Busy bit set after write.
    }

    #[test]
    fn ct_changes_are_forwarded_including_zero() {
        let mut sound = make_sound();
        sound.io_write(0x00, 0x1B);
        sound.io_write(0x01, 0xC0);
        assert_eq!(sound.sample.ct, 3);
        sound.io_write(0x01, 0x00);
        assert_eq!(sound.sample.ct, 0);
    }
}
