//! Hôte 68000 : séparation CPU/hôte et implémentation du bus, commune aux deux cartes.
//! spec: docs/ARCHITECTURE.md §Ordonnanceur

use puce_m68k::bus::Bus;
use puce_m68k::cpu::Cpu as Cpu68k;
use puce_m68k::pins::Pins;
use s16_common::clock::{ClockSpec, Tick};
use s16_common::video::Framebuffer;

use crate::hw::Hw;
use crate::vblank::{vblank_event, Scene};

/// Hôte 68000 : emprunte tout sauf le CPU lui-même.
pub struct Host68k<'a> {
    pub hw: &'a mut Hw,
    /// Compteur programme au début de l'horloge : un préchargement lit toujours à cette adresse.
    pub pc: u32,
    /// Diviseurs de la carte, copiés pour éviter de les relire à chaque horloge.
    pub clock: ClockSpec,
    pub z80: &'a mut puce_z80::Cpu,
    pub now: &'a mut Tick,
    pub frame_start: &'a mut Tick,
    pub irq4: &'a mut bool,
    pub frame_done: &'a mut bool,
    /// Drapeau « VBLANK déjà fait pour cette trame ».
    pub vblank_done: &'a mut bool,
    /// Framebuffer (sortie du rendu).
    pub fb: &'a mut Framebuffer,
    /// ROM tuiles.
    pub tiles: &'a [u8],
    /// ROM sprites.
    pub sprites: &'a [u16],
    /// 16B : format de tuiles « alternatif » du jeu.
    pub alt_tiles: bool,
}

impl super::machine::Machine {
    /// Sépare le CPU de l'hôte (qui emprunte tout le reste).
    pub fn split(&mut self) -> (&mut Cpu68k, Host68k<'_>) {
        let clock = self.hw.clock();
        let pc = self.cpu.regs.pc & 0x00FF_FFFE;
        (
            &mut self.cpu,
            Host68k {
                hw: &mut self.hw,
                pc,
                clock,
                z80: &mut self.z80,
                now: &mut self.now,
                frame_start: &mut self.frame_start,
                irq4: &mut self.irq4,
                frame_done: &mut self.frame_done,
                vblank_done: &mut self.vblank_done,
                fb: &mut self.fb,
                tiles: &self.tiles,
                sprites: &self.sprites,
                alt_tiles: self.alt_tiles,
            },
        )
    }
}

impl Host68k<'_> {
    /// Rattrape la carte son, un T-state à la fois.
    fn run_sound(&mut self) {
        while self.hw.sound_time() + self.clock.z80 <= *self.now {
            self.sound_tick();
        }
    }

    /// System 18 : le VDP lit la position horizontale de l'accès.
    fn before_access(&mut self) {
        if let Hw::S(h) = &mut *self.hw {
            h.set_hpos(*self.now);
        }
    }

    /// Un T-state du Z80 et de sa carte.
    pub(crate) fn sound_tick(&mut self) {
        self.hw.sound_tick(self.z80);
    }

    fn render(&mut self) {
        if let Hw::S(h) = &mut *self.hw {
            // la ligne 224 commence avant l'image et l'IRQ4
            h.line_events(*self.now);
            h.render(self.tiles, self.sprites, self.fb);
            *self.irq4 = true;
            return;
        }
        let scene = Scene {
            board: self.hw.board(),
            video: self.hw.video(),
            ctl: self.hw.ctl(),
            latch: self.hw.latch(),
            tiles: self.tiles,
            sprites: self.sprites,
            sprite_banks: self.hw.sprite_banks(),
            alt_tiles: self.alt_tiles,
        };
        vblank_event(self.fb, &scene, self.irq4);
        self.hw.run_mcu_sim();
        // avec un i8751, le VBLANK n'interrompt que lui : le 68000 attend sa demande
        if self.hw.has_mcu() {
            *self.irq4 = false;
        }
    }
}

/// Lecture à déchiffrer comme instruction sur un 68000 chiffré.
///
/// Choix : seuls les préchargements le sont ; les lectures relatives au PC ont le même code
/// fonction (2 ou 6) mais visent une autre adresse (non tranché, voir docs/QUESTIONS.md Q-FC68K).
/// Les vecteurs de démarrage (adresses 0 à 7,
/// lus avec PC = 0) le sont aussi ; puce-m68k les annonce comme des données.
fn is_opcode_access(addr: u32, fc: u8, pc: u32) -> bool {
    (fc & 3 == 2 && addr == pc) || (pc == 0 && addr < 8)
}

impl Bus for Host68k<'_> {
    fn read(&mut self, addr: u32, fc: u8, _uds: bool, _lds: bool) -> u16 {
        self.before_access();
        if is_opcode_access(addr, fc, self.pc) {
            self.hw.fetch16(addr)
        } else {
            self.hw.read16(addr)
        }
    }

    fn write(&mut self, addr: u32, _fc: u8, uds: bool, lds: bool, data: u16) {
        self.before_access();
        self.hw.write16(addr, uds, lds, data);
    }

    fn ipl(&mut self) -> u8 {
        let vblank = if *self.irq4 { 4 } else { 0 };
        self.hw.mapper_irq().max(vblank)
    }

    fn int_ack(&mut self, level: u8) -> Option<u8> {
        // Autovecteur : effacer la demande acquittée.
        if level == 4 {
            *self.irq4 = false;
        }
        self.hw.ack_mapper_irq(level);
        if let Some(chip) = self.hw.fd1094() {
            chip.interrupt();
        }
        None
    }

    fn on_tick(&mut self, _pins: Pins) {
        *self.now += self.clock.m68k;
        self.run_sound();
        let elapsed = self.now.saturating_sub(*self.frame_start);

        // Événement VBLANK : rendu puis IRQ4 (une fois par trame).
        if !*self.vblank_done && elapsed >= self.clock.vblank_offset() {
            self.render();
            *self.vblank_done = true;
        }
        self.hw.run_mcu(*self.now, *self.vblank_done);
        // 16B : registres de défilement verrouillés à la ligne 261.
        self.hw.latch_event(*self.now, *self.frame_start);

        if elapsed >= self.clock.frame() {
            *self.frame_done = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_opcode_access;

    #[test]
    fn only_prefetches_and_reset_vectors_are_opcodes() {
        assert!(
            is_opcode_access(0x400, 6, 0x400),
            "préchargement superviseur"
        );
        assert!(
            is_opcode_access(0x400, 2, 0x400),
            "préchargement utilisateur"
        );
        assert!(
            !is_opcode_access(0x1000, 6, 0x400),
            "lecture relative au PC"
        );
        assert!(!is_opcode_access(0x400, 5, 0x400), "lecture de donnée");
        assert!(is_opcode_access(6, 5, 0), "vecteur de démarrage");
        assert!(
            !is_opcode_access(6, 5, 0x400),
            "lecture des vecteurs en cours de jeu"
        );
    }
}
