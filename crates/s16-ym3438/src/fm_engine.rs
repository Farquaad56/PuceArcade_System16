// license:BSD-3-Clause
// copyright-holders:Aaron Giles
//! Moteur FM : un ensemble d'opérateurs et de canaux formant un coeur FM Yamaha.
//! Porté de ref/ymfm/src/ymfm_fm.h (l.345-463) et ymfm_fm.ipp (l.1180-1592).
//!
//! PORT-NOTE : `fm_engine_base<opm_registers>` devient un type concret. L'interface hôte
//! est passée en argument (`intf: &mut dyn YmfmInterface`) aux méthodes qui l'appellent. Dans ymfm,
//! `ymfm_sync_mode_write` et `ymfm_sync_check_interrupts` appellent par défaut directement
//! `engine_mode_write` / `engine_check_interrupts` : ce comportement par défaut est reproduit ici
//! (appel direct), car un trait Rust ne peut pas rappeler le moteur qui le borrow. `save_restore`,
//! le log des écritures, les `output_rhythm_*` et la branche `rhythm_enable` (OPL) ne sont pas portés.
//! `DYNAMIC_OPS` est faux pour l'OPN : `assign_operators` n'est appelé qu'à la construction.

use crate::fm_channel::FmChannel;
use crate::fm_operator::{FmOperator, KEYON_NORMAL};
use crate::opn_regs::OpnRegisters;
#[path = "fm_engine_timers.rs"]
mod timers;

use s16_ym2151::common::{bitfield, Output, YmfmInterface};

const CHANNELS: usize = OpnRegisters::CHANNELS as usize;
const OPERATORS: usize = OpnRegisters::OPERATORS as usize;
const ALL_CHANNELS: u32 = OpnRegisters::ALL_CHANNELS;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FmEngine {
    /// Compteur d'enveloppe ; les 2 bits bas sont un sous-compteur.
    env_counter: u32,
    /// Registre de statut courant.
    status: u8,
    /// Facteur de prescale (2/3/6).
    clock_prescale: u8,
    /// Masque des bits qui signalent des IRQ.
    irq_mask: u8,
    /// État IRQ courant.
    irq_state: u8,
    /// État de marche des deux timers.
    timer_running: [u8; 2],
    /// 8 bits bas du nombre total d'horloges traitées.
    total_clocks: u8,
    /// Masque des canaux actifs (calculé par prepare).
    active_channels: u32,
    /// Masque des canaux modifiés.
    modified_channels: u32,
    /// Compteur pour les balayages périodiques de prepare.
    prepare_count: u32,
    /// Accès aux registres.
    regs: OpnRegisters,
    channel: [FmChannel; CHANNELS],
    operator: [FmOperator; OPERATORS],
    /// Débogueur : sortie de chaque canal au dernier échantillon (gauche, sinon droite).
    #[serde(skip)]
    channel_out: [i32; CHANNELS],
    /// Débogueur : canaux exclus de la somme (bit n = canal n ; 0 = son normal).
    #[serde(skip)]
    mute: u32,
}

impl Default for FmEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl FmEngine {
    pub const OUTPUTS: u32 = OpnRegisters::OUTPUTS;
    pub const CHANNELS: u32 = OpnRegisters::CHANNELS;
    pub const ALL_CHANNELS: u32 = OpnRegisters::ALL_CHANNELS;
    pub const OPERATORS: u32 = OpnRegisters::OPERATORS;
    pub const STATUS_TIMERA: u8 = OpnRegisters::STATUS_TIMERA;
    pub const STATUS_TIMERB: u8 = OpnRegisters::STATUS_TIMERB;
    pub const STATUS_BUSY: u8 = OpnRegisters::STATUS_BUSY;
    pub const STATUS_IRQ: u8 = OpnRegisters::STATUS_IRQ;

    /// Constructeur.
    pub fn new() -> Self {
        let mut engine = FmEngine {
            env_counter: 0,
            status: 0,
            clock_prescale: OpnRegisters::DEFAULT_PRESCALE as u8,
            irq_mask: Self::STATUS_TIMERA | Self::STATUS_TIMERB,
            irq_state: 0,
            timer_running: [0, 0],
            total_clocks: 0,
            active_channels: ALL_CHANNELS,
            modified_channels: ALL_CHANNELS,
            prepare_count: 0,
            regs: OpnRegisters::new(),
            // crée les canaux
            channel: std::array::from_fn(|chnum| {
                FmChannel::new(OpnRegisters::channel_offset(chnum as u32))
            }),
            // crée les opérateurs
            operator: std::array::from_fn(|opnum| {
                FmOperator::new(OpnRegisters::operator_offset(opnum as u32))
            }),
            channel_out: [0; CHANNELS],
            mute: 0,
        };

        // affectation initiale des opérateurs
        engine.assign_operators();
        engine
    }

    /// Remet l'état global à zéro.
    pub fn reset(&mut self, intf: &mut dyn YmfmInterface) {
        // remet à zéro tous les bits de statut
        self.set_reset_status(0, 0xff, intf);

        // initialisation propre au type de registres
        self.regs.reset();

        // écrit explicitement le registre de mode car il a des effets de bord
        self.write(OpnRegisters::REG_MODE as u16, 0, intf);

        // remet à zéro les canaux
        for chan in self.channel.iter_mut() {
            chan.reset();
        }

        // remet à zéro les opérateurs
        for op in self.operator.iter_mut() {
            op.reset();
        }
    }

    /// Fonction d'horloge principale : fait avancer tous les canaux d'un pas.
    pub fn clock(&mut self, chanmask: u32) -> u32 {
        // met à jour le compteur d'horloge
        self.total_clocks = self.total_clocks.wrapping_add(1);

        // si quelque chose a été modifié, prépare ; prépare aussi tous les 4k échantillons
        // pour détecter les notes qui se terminent
        // PORT-NOTE : `m_prepare_count++` n'est évalué que si `m_modified_channels == 0` (court-circuit).
        let need_prepare = if self.modified_channels != 0 {
            true
        } else {
            let c = self.prepare_count >= 4096;
            self.prepare_count = self.prepare_count.wrapping_add(1);
            c
        };
        if need_prepare {
            // appelle chaque canal pour qu'il se prépare
            self.active_channels = 0;
            for chnum in 0..CHANNELS {
                if bitfield(chanmask, chnum as i32, 1) != 0
                    && self.channel[chnum].prepare(&mut self.operator, &mut self.regs)
                {
                    self.active_channels |= 1 << chnum;
                }
            }

            // remet à zéro les canaux modifiés et le compteur de prepare
            self.modified_channels = 0;
            self.prepare_count = 0;
        }

        // diviseur d'horloge d'enveloppe (3 pour l'OPN) : incrémente de 1 et déborde manuellement
        // quand on atteint le diviseur
        self.env_counter = self.env_counter.wrapping_add(1);
        if bitfield(self.env_counter, 0, 2) == OpnRegisters::EG_CLOCK_DIVIDER {
            self.env_counter = self
                .env_counter
                .wrapping_add(4 - OpnRegisters::EG_CLOCK_DIVIDER);
        }

        // cadence le générateur de bruit et le LFO
        let lfo_raw_pm = self.regs.clock_noise_and_lfo();

        // met à jour l'état de tous les canaux et opérateurs
        for chnum in 0..CHANNELS {
            if bitfield(chanmask, chnum as i32, 1) != 0 {
                self.channel[chnum].clock(
                    self.env_counter,
                    lfo_raw_pm,
                    &mut self.operator,
                    &self.regs,
                );
            }
        }

        // retourne le compteur d'enveloppe (sert à cadencer l'ADPCM-A)
        self.env_counter
    }

    /// Calcule la somme des sorties des canaux concernés.
    pub fn output(&mut self, output: &mut Output<2>, rshift: u32, clipmax: i32, mut chanmask: u32) {
        // exclut les canaux inactifs
        chanmask &= self.active_channels;

        // PORT-NOTE : la branche `rhythm_enable` (OPL) est omise : toujours 0 sur OPM.
        // PORT-NOTE : chaque canal est calculé dans sa propre sortie puis ajouté (la somme
        // entière est inchangée), pour garder sa sortie et pouvoir l'exclure (débogueur)
        for chnum in 0..CHANNELS {
            let mut ch = Output::<2> { data: [0, 0] };
            if bitfield(chanmask, chnum as i32, 1) != 0 {
                self.channel[chnum].output_4op(
                    &mut ch,
                    rshift,
                    clipmax,
                    &self.operator,
                    &self.regs,
                );
                if self.mute & (1 << chnum) == 0 {
                    output.add(&ch);
                }
            }
            self.channel_out[chnum] = if ch.data[0] != 0 {
                ch.data[0]
            } else {
                ch.data[1]
            };
        }
    }

    /// Débogueur : sortie de chaque canal au dernier échantillon.
    pub fn channel_out(&self) -> &[i32; CHANNELS] {
        &self.channel_out
    }

    /// Débogueur : canaux en train de jouer (enveloppe non éteinte, bit n = canal n).
    pub fn active_channels(&self) -> u32 {
        self.active_channels
    }

    /// Débogueur : canaux exclus de la somme (bit n = canal n ; 0 = son normal).
    pub fn set_mute(&mut self, mask: u32) {
        self.mute = mask;
    }

    /// Gère les écritures dans les registres OPM.
    pub fn write(&mut self, regnum: u16, data: u8, intf: &mut dyn YmfmInterface) {
        // cas spécial : les écritures du registre de mode peuvent affecter les IRQ ;
        // ymfm les planifie via l'interface pour garantir l'ordre avec les timers
        if regnum as u32 == OpnRegisters::REG_MODE {
            self.engine_mode_write(data, intf);
            return;
        }

        // pour l'instant on marque tous les canaux comme modifiés
        self.modified_channels = ALL_CHANNELS;

        // la plupart des écritures sont passives, consommées seulement au besoin
        let (keyon, keyon_channel, keyon_opmask) = self.regs.write(regnum, data);
        if keyon {
            // écritures du ou des registres key on
            if (keyon_channel as usize) < CHANNELS {
                // key on/off d'un canal normal
                self.channel[keyon_channel as usize].keyonoff(
                    keyon_opmask,
                    KEYON_NORMAL,
                    &mut self.operator,
                );
            }
        }
    }

    /// État courant des drapeaux de statut.
    pub fn status(&self) -> u8 {
        self.status & !Self::STATUS_BUSY & !(self.regs.status_mask() as u8)
    }

    /// Met/remet des bits du registre de statut en mettant à jour l'IRQ.
    pub fn set_reset_status(&mut self, set: u8, reset: u8, intf: &mut dyn YmfmInterface) -> u8 {
        self.status = (self.status | set) & !(reset | Self::STATUS_BUSY);
        self.engine_check_interrupts(intf);
        self.status & !(self.regs.status_mask() as u8)
    }

    /// Fixe le masque d'IRQ.
    pub fn set_irq_mask(&mut self, mask: u8, intf: &mut dyn YmfmInterface) {
        self.irq_mask = mask;
        self.engine_check_interrupts(intf);
    }

    /// Prescale d'horloge courant.
    pub fn clock_prescale(&self) -> u32 {
        self.clock_prescale as u32
    }

    /// Fixe le facteur de prescale (2/3/6).
    pub fn set_clock_prescale(&mut self, prescale: u32) {
        self.clock_prescale = prescale as u8;
    }

    /// Calcule la fréquence d'échantillonnage.
    pub fn sample_rate(&self, baseclock: u32) -> u32 {
        baseclock / (self.clock_prescale as u32 * OpnRegisters::OPERATORS)
    }

    /// Accès aux registres.
    pub fn regs(&self) -> &OpnRegisters {
        &self.regs
    }

    pub fn regs_mut(&mut self) -> &mut OpnRegisters {
        &mut self.regs
    }

    /// Invalide les caches.
    pub fn invalidate_caches(&mut self) {
        self.modified_channels = ALL_CHANNELS;
    }

    pub fn debug_channel(&self, index: usize) -> &FmChannel {
        &self.channel[index]
    }

    pub fn debug_operator(&self, index: usize) -> &FmOperator {
        &self.operator[index]
    }

    /// Récupère l'affectation courante opérateurs -> canaux et l'applique.
    fn assign_operators(&mut self) {
        let mut map = [0u32; 6];
        self.regs.operator_map(&mut map);

        for (chnum, chan_map) in map.iter().enumerate() {
            for index in 0..4usize {
                let opnum = bitfield(*chan_map, 8 * index as i32, 8);
                let op = if opnum == 0xff {
                    None
                } else {
                    Some(opnum as usize)
                };
                self.channel[chnum].assign(index, op, &mut self.operator);
            }
        }
    }
}
