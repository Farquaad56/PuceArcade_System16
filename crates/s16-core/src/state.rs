//! Savestates : `Machine::save_state` et `Machine::load_state`.
//! Modèle : ref/cps1/crates/cps-core/src/state.rs.
//!
//! Format : magic `S16S`, version u32 (little-endian), puis la structure [`State`] en bincode.
//! Les ROMs ne sont pas sauvegardées. Les deux CPU sont sauvés à une frontière d'instruction.
//! Limite connue (Q-M68KSTATE) : l'état STOP du 68000 n'est pas sauvegardé.

use bincode::Options;
use puce_m68k::state::CpuState;
use s16_bus::i8255::Ppi;
use s16_bus::sound16a::Sound16AState;
use s16_bus::upd7751::Upd7751State;
use s16_common::clock::{Tick, CLOCK_16A};
use s16_common::input::{Dips, InputState};
use s16_common::video::{HEIGHT, WIDTH};
use s16_gfx::mem::{VideoCtl, VideoMem};
use serde::{Deserialize, Serialize};

use crate::machine::Machine;

const MAGIC: &[u8; 4] = b"S16S";
const VERSION: u32 = 1;
/// Taille maximale d'un état (borne les allocations sur des données corrompues).
const LIMIT: u64 = 4 << 20;

/// Registres du 68000 : d, a, usp, ssp, sr, pc, prefetch.
type M68 = ([u32; 8], [u32; 7], u32, u32, u16, u32, [u16; 2]);

#[derive(Serialize, Deserialize)]
struct State {
    game: String,
    m68k: M68,
    z80: puce_z80::CpuState,
    sound_port: (u64, Option<u8>, bool),
    sound_time: Tick,
    sound: Sound16AState,
    samples: Upd7751State,
    workram: Vec<u16>,
    video: VideoMem,
    ctl: VideoCtl,
    ppi: Ppi,
    /// service, p1, p2, dsw1, dsw2
    inputs: [u8; 5],
    now: Tick,
    frame_start: Tick,
    frame: u64,
    /// irq4, frame_done, vblank_done
    flags: [bool; 3],
    pixels: Vec<u32>,
}

fn codec() -> impl Options {
    bincode::DefaultOptions::new()
        .with_limit(LIMIT)
        .reject_trailing_bytes()
}

fn check(what: &str, len: usize, expected: usize) -> Result<(), String> {
    if len == expected {
        Ok(())
    } else {
        Err(format!("savestate : {what} de {len}, {expected} attendus"))
    }
}

impl State {
    /// Tout ce qui pourrait faire planter ou boucler la machine est vérifié avant application.
    fn validate(&self, m: &Machine) -> Result<(), String> {
        if self.game != m.game {
            return Err(format!(
                "savestate : jeu {}, machine {} (autre jeu)",
                self.game, m.game
            ));
        }
        check("RAM de travail", self.workram.len(), m.bus.workram.len())?;
        check(
            "tile RAM",
            self.video.tileram.len(),
            m.bus.video.tileram.len(),
        )?;
        check(
            "text RAM",
            self.video.textram.len(),
            m.bus.video.textram.len(),
        )?;
        check(
            "sprite RAM",
            self.video.spriteram.len(),
            m.bus.video.spriteram.len(),
        )?;
        check(
            "palette",
            self.video.paletteram.len(),
            m.bus.video.paletteram.len(),
        )?;
        check("RAM son", self.sound.ram.len(), m.sound.io.ram.len())?;
        check("image", self.pixels.len(), WIDTH * HEIGHT)?;
        // La carte son suit le 68000 de très près : un grand écart ferait boucler la machine.
        if self.sound_time.abs_diff(self.now) > CLOCK_16A.frame() || self.frame_start > self.now {
            return Err("savestate : horloges incohérentes".to_string());
        }
        Ok(())
    }
}

impl Machine {
    /// Sérialise tout l'état. Termine d'abord l'instruction en cours des deux CPU.
    pub fn save_state(&mut self) -> Result<Vec<u8>, String> {
        self.finish_instruction();
        self.finish_z80_instruction();
        let state = self.capture()?;
        let mut data = Vec::with_capacity(0x30000);
        data.extend_from_slice(MAGIC);
        data.extend_from_slice(&VERSION.to_le_bytes());
        codec()
            .serialize_into(&mut data, &state)
            .map_err(|e| format!("savestate : écriture impossible : {e}"))?;
        Ok(data)
    }

    fn finish_z80_instruction(&mut self) {
        let (_, mut host) = self.split();
        while !host.z80.at_instruction_boundary() {
            host.sound_tick();
        }
    }

    fn capture(&self) -> Result<State, String> {
        let r = self.cpu.state();
        let z80 = self
            .z80
            .save_state()
            .ok_or("savestate : Z80 en cours d'instruction")?;
        let (i, d) = (self.bus.inputs, self.bus.dips);
        Ok(State {
            game: self.game.to_string(),
            m68k: (r.d, r.a, r.usp, r.ssp, r.sr, r.pc, r.prefetch),
            z80,
            sound_port: self.sound.port_state(),
            sound_time: self.sound.time,
            sound: self.sound.io.save_state(),
            samples: self.sound.io.sample.save_state(),
            workram: self.bus.workram.clone(),
            video: self.bus.video.clone(),
            ctl: self.bus.ctl,
            ppi: self.bus.ppi.clone(),
            inputs: [i.service, i.p1, i.p2, d.dsw1, d.dsw2],
            now: self.now,
            frame_start: self.frame_start,
            frame: self.frame,
            flags: [self.irq4, self.frame_done, self.vblank_done],
            pixels: self.fb.pixels.to_vec(),
        })
    }

    /// Restaure un état produit par `save_state` pour le même jeu.
    /// Tout est lu et vérifié avant la moindre modification : en cas d'erreur, rien ne change.
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        let body = data
            .strip_prefix(MAGIC.as_slice())
            .ok_or("savestate : magic S16S absent")?;
        let (version, body) = body.split_first_chunk::<4>().ok_or("savestate : tronqué")?;
        let version = u32::from_le_bytes(*version);
        if version != VERSION {
            return Err(format!("savestate : version {version} non prise en charge"));
        }
        let state: State = codec()
            .deserialize(body)
            .map_err(|e| format!("savestate illisible : {e}"))?;
        state.validate(self)?;
        self.apply(state);
        Ok(())
    }

    fn apply(&mut self, s: State) {
        let (d, a, usp, ssp, sr, pc, prefetch) = s.m68k;
        self.cpu.load_state(&CpuState {
            d,
            a,
            usp,
            ssp,
            sr,
            pc,
            prefetch,
        });
        self.z80.load_state(&s.z80);
        self.sound.set_port_state(s.sound_port);
        self.sound.time = s.sound_time;
        self.sound.io.load_state(s.sound);
        self.sound.io.sample.load_state(s.samples);
        self.bus.workram = s.workram;
        self.bus.video = s.video;
        // le masque des couches est un réglage du débogueur, pas un état de la machine
        let layer_mask = self.bus.ctl.layer_mask;
        self.bus.ctl = s.ctl;
        self.bus.ctl.layer_mask = layer_mask;
        self.bus.ppi = s.ppi;
        let [service, p1, p2, dsw1, dsw2] = s.inputs;
        self.bus.inputs = InputState { service, p1, p2 };
        self.bus.dips = Dips { dsw1, dsw2 };
        self.now = s.now;
        self.frame_start = s.frame_start;
        self.frame = s.frame;
        [self.irq4, self.frame_done, self.vblank_done] = s.flags;
        self.fb.pixels.copy_from_slice(&s.pixels);
    }
}
