//! Hôte 68000 pour System 16A : séparation CPU/hôte et implémentation du bus.
//! spec: docs/ARCHITECTURE.md §Ordonnanceur

use puce_m68k::bus::Bus;
use puce_m68k::cpu::Cpu as Cpu68k;
use puce_m68k::pins::Pins;
use s16_bus::mainbus::{BusEffect, MainBus};
use s16_bus::map16a::Bus16A;
use s16_bus::sample_chip::NullSample;
use s16_bus::sound16a::Sound16A;
use s16_bus::soundboard::SoundBoard;
use s16_common::clock::{Tick, CLOCK_16A};
use s16_common::video::Framebuffer;

/// Hôte 68000 : emprunte tout sauf le CPU lui-même.
pub struct Host68k<'a> {
    pub bus: &'a mut Bus16A,
    pub sound: &'a mut SoundBoard<Sound16A<NullSample>>,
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
}

impl super::machine::Machine {
    /// Sépare le CPU de l'hôte (qui emprunte tout le reste).
    pub fn split(&mut self) -> (&mut Cpu68k, Host68k<'_>) {
        (
            &mut self.cpu,
            Host68k {
                bus: &mut self.bus,
                sound: &mut self.sound,
                z80: &mut self.z80,
                now: &mut self.now,
                frame_start: &mut self.frame_start,
                irq4: &mut self.irq4,
                frame_done: &mut self.frame_done,
                vblank_done: &mut self.vblank_done,
                fb: &mut self.fb,
                tiles: &self.tiles,
                sprites: &self.sprites,
            },
        )
    }
}

impl Host68k<'_> {
    /// La NMI du Z80 suit le bit 7 du port C du PPI (active à 0).
    fn update_nmi(&mut self) {
        self.sound.io.nmi = self.bus.ppi.port_c_out_public() & 0x80 == 0;
    }

    /// Rattrape la carte son, un T-state à la fois.
    fn run_sound(&mut self) {
        while self.sound.time + CLOCK_16A.z80 <= *self.now {
            self.sound.io.advance(self.sound.time);
            self.sound.tick(self.z80);
            if self.sound.io.ack {
                // Le Z80 a lu le latch : acquittement du PPI.
                self.sound.io.ack = false;
                self.bus.ppi.pc6_w(false);
                self.update_nmi();
            }
        }
    }
}

impl Bus for Host68k<'_> {
    fn read(&mut self, addr: u32, _fc: u8, _uds: bool, _lds: bool) -> u16 {
        self.bus.read16(addr)
    }

    fn write(&mut self, addr: u32, _fc: u8, uds: bool, lds: bool, data: u16) {
        if let BusEffect::PpiWrite { .. } = self.bus.write16(addr, uds, lds, data) {
            // Le port A est le latch son (un changement de mode le remet à 0).
            self.sound.io.latch = self.bus.ppi.port_a();
            self.update_nmi();
        }
    }

    fn ipl(&mut self) -> u8 {
        if *self.irq4 {
            4
        } else {
            0
        }
    }

    fn int_ack(&mut self, _level: u8) -> Option<u8> {
        // Autovecteur : effacer le drapeau IRQ4.
        *self.irq4 = false;
        None
    }

    fn on_tick(&mut self, _pins: Pins) {
        *self.now += CLOCK_16A.m68k;
        self.run_sound();

        // Événement VBLANK : rendu puis IRQ4 (une fois par trame).
        if !*self.vblank_done && *self.now >= *self.frame_start + CLOCK_16A.vblank_offset() {
            crate::vblank::vblank_event(
                self.fb,
                &self.bus.video,
                &self.bus.ctl,
                self.tiles,
                self.sprites,
                self.irq4,
            );
            *self.vblank_done = true;
        }

        if *self.now >= *self.frame_start + CLOCK_16A.frame() {
            *self.frame_done = true;
        }
    }
}
