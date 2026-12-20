use std::f64::consts::PI;

pub const SR: usize = 44100;

// Tudo aqui é derivado da seed (hash da palavra). Não há listas de modos,
// progressões, instrumentos ou ritmos: cada música sorteia a sua própria
// escala, compasso, harmonia, timbres, bateria, melodia, forma e efeitos.

// ---------- seed + RNG ----------

pub fn seed_from_word(word: &str) -> u64 {
    // FNV-1a 64 bits: estável entre execuções e máquinas.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in word.trim().to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub struct Rng(pub u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn r(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f()
    }
    fn int(&mut self, lo: i32, hi: i32) -> i32 {
        lo + self.below((hi - lo + 1) as usize) as i32
    }
    fn chance(&mut self, p: f64) -> bool {
        self.f() < p
    }
    fn weighted(&mut self, w: &[f64]) -> usize {
        let total: f64 = w.iter().sum();
        let mut x = self.f() * total;
        for (i, &v) in w.iter().enumerate() {
            if x < v {
                return i;
            }
            x -= v;
        }
        w.len() - 1
    }
}

pub const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

// ---------- timbres gerados ----------

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Lead,
    Pad,
    Bass,
    Arp,
    Comp,
}

#[derive(Clone)]
pub struct Timbre {
    pub harm: Vec<f64>,    // amplitude de cada harmônico (1..N)
    pub bright_decay: f64, // harmônicos agudos morrem mais rápido (efeito de filtro)
    pub detune: f64,       // 2º oscilador desafinado (0 = desligado)
    pub fm_index: f64,
    pub fm_ratio: f64,
    pub fm_decay: f64,
    pub inharm: f64, // estica os parciais (sinos, metais percussivos)
    pub atk: f64,
    pub decay: f64,
    pub rel: f64,
    pub vib_rate: f64,
    pub vib_depth: f64,
    pub noise: f64,
}

impl Timbre {
    fn random(rng: &mut Rng, role: Role) -> Timbre {
        let (nlo, nhi, atk, decay, rel) = match role {
            Role::Lead => (3, 14, (0.004, 0.16), (0.0, 2.8), (0.12, 0.5)),
            Role::Pad => (3, 9, (0.2, 0.9), (0.0, 0.3), (0.4, 1.0)),
            Role::Bass => (2, 7, (0.004, 0.03), (0.4, 3.0), (0.08, 0.2)),
            Role::Arp => (2, 9, (0.002, 0.012), (2.0, 9.0), (0.06, 0.25)),
            Role::Comp => (3, 10, (0.002, 0.04), (0.8, 6.0), (0.08, 0.3)),
        };
        let n = rng.int(nlo, nhi) as usize;
        let rolloff = rng.r(1.1, 2.6);
        let even = rng.r(0.1, 1.0);
        let harm: Vec<f64> = (1..=n)
            .map(|k| {
                let kk = k as f64;
                let mut a = kk.powf(-rolloff) * rng.r(0.8, 1.2);
                if k % 2 == 0 {
                    a *= even;
                }
                a
            })
            .collect();
        let fm_p = match role {
            Role::Arp => 0.65,
            Role::Comp => 0.5,
            Role::Lead => 0.4,
            _ => 0.2,
        };
        let fm_on = rng.chance(fm_p);
        let ratios = [0.5, 1.0, 1.0, 2.0, 2.0, 3.0, 4.0];
        let sustained = matches!(role, Role::Pad | Role::Lead);
        Timbre {
            harm,
            bright_decay: if rng.chance(0.55) {
                rng.r(0.05, 1.2)
            } else {
                0.0
            },
            detune: if matches!(role, Role::Pad | Role::Lead | Role::Comp) && rng.chance(0.65) {
                rng.r(0.0008, 0.0025)
            } else {
                0.0
            },
            fm_index: if fm_on { rng.r(0.3, 1.8) } else { 0.0 },
            fm_ratio: ratios[rng.below(ratios.len())],
            fm_decay: rng.r(1.0, 14.0),
            inharm: 0.0,
            atk: rng.r(atk.0, atk.1),
            decay: rng.r(decay.0, decay.1),
            rel: rng.r(rel.0, rel.1),
            vib_rate: rng.r(3.5, 6.5),
            vib_depth: if sustained && rng.chance(0.6) {
                rng.r(0.002, 0.005)
            } else {
                0.0
            },
            noise: if rng.chance(0.2) {
                rng.r(0.005, 0.03)
            } else {
                0.0
            },
        }
    }

    pub fn describe(&self) -> String {
        let mut s = format!(
            "{} parciais, ataque {:.0} ms",
            self.harm.len(),
            self.atk * 1000.0
        );
        if self.fm_index > 0.0 {
            s += &format!(", FM {:.1}x/{:.1}", self.fm_ratio, self.fm_index);
        }
        if self.detune > 0.0 {
            s += ", desafinado";
        }
        if self.inharm > 0.0 {
            s += ", inarmônico";
        }
        if self.noise > 0.0 {
            s += ", com sopro";
        }
        s
    }
}

// ---------- estrutura da música ----------

#[derive(Clone, Copy)]
pub struct Note {
    pub start: usize, // em passos (semicolcheias) desde o início da frase
    pub len: usize,
    pub idx: i32, // grau na escala (n = uma oitava acima)
}

pub struct Kit {
    pub kick: Vec<f64>,
    pub snare: Vec<f64>,
    pub hat: Vec<f64>,
    pub perc: Vec<f64>,
    pub k_f0: f64,
    pub k_f1: f64,
    pub k_pd: f64,
    pub k_len: f64,
    pub s_hp: f64,
    pub s_tone: f64,
    pub s_tf: f64,
    pub s_len: f64,
    pub h_hp: f64,
    pub h_len: f64,
    pub p_f: f64,
}

pub struct Song {
    pub root: i32,
    pub scale: Vec<i32>,
    pub bpm: f64,
    pub swing: f64,
    pub steps: usize,       // passos (semicolcheias) por compasso
    pub groups: Vec<usize>, // início de cada grupo de acentuação
    pub prog: Vec<i32>,
    pub sec_len: usize, // compassos por seção
    pub chord4: bool,
    pub voice_oct: i32,
    pub bass_on: bool,
    pub bass_pat: Vec<(usize, usize, u8)>,
    pub pad_on: bool,
    pub arp_on: bool,
    pub arp_pat: Vec<usize>,
    pub arp_rate: usize,
    pub comp_on: bool,
    pub comp_pat: Vec<(usize, usize)>,
    pub drums_on: bool,
    pub kit: Kit,
    pub phrases: Vec<Vec<Note>>,
    pub lead: Timbre,
    pub pad: Timbre,
    pub bass: Timbre,
    pub arp: Timbre,
    pub comp: Timbre,
    pub mix: [f64; 5], // lead, pad, bass, arp, comp
    pub lead_pan: f64,
    pub arp_pan: f64,
    pub form_seq: Vec<usize>,
    pub mod_semi: i32,
    pub break_p: f64,
    pub wet: f32,
    pub room: f32,
    pub echo: Option<(usize, f64)>,
    pub lp: Option<f32>,
    pub vinyl: f64,
}

impl Song {
    pub fn n(&self) -> i32 {
        self.scale.len() as i32
    }
    /// Ajusta o nº de compassos pedido a um múltiplo do tamanho da seção.
    pub fn fit_bars(&self, bars: usize) -> usize {
        (bars.clamp(8, 128) / self.sec_len).max(2) * self.sec_len
    }
}

fn pitch(s: &Song, idx: i32, up: i32) -> f64 {
    let n = s.n();
    let oct = idx.div_euclid(n);
    let step = idx.rem_euclid(n) as usize;
    (s.root + up + 12 * oct + s.scale[step]) as f64
}
pub fn midi_of(s: &Song, idx: i32) -> f64 {
    pitch(s, idx, 0)
}
pub fn hz(m: f64) -> f64 {
    440.0 * 2f64.powf((m - 69.0) / 12.0)
}

pub fn scale_name(s: &Song) -> String {
    format!(
        "{} notas ({})",
        s.scale.len(),
        s.scale
            .iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join("-")
    )
}

pub fn info_lines(s: &Song) -> Vec<String> {
    vec![
        format!(
            "tom:      {} · escala de {}",
            NOTE_NAMES[(s.root % 12) as usize],
            scale_name(s)
        ),
        format!(
            "compasso: {} passos (grupos de {}) · {:.0} bpm · swing {:.0}%",
            s.steps,
            groups_desc(s),
            s.bpm,
            s.swing * 100.0
        ),
        format!(
            "graus:    {:?} ({} compassos por seção)",
            s.prog.iter().map(|d| d + 1).collect::<Vec<_>>(),
            s.sec_len
        ),
        format!("melodia:  {}", s.lead.describe()),
        format!(
            "acordes:  {}{}",
            if s.pad_on {
                s.pad.describe()
            } else {
                "sem pad".into()
            },
            if s.comp_on {
                format!(" | ritmo: {}", s.comp.describe())
            } else {
                String::new()
            }
        ),
        format!(
            "arpejo:   {}",
            if s.arp_on {
                s.arp.describe()
            } else {
                "sem arpejo".into()
            }
        ),
        format!(
            "baixo:    {} | bateria: {}",
            if s.bass_on {
                s.bass.describe()
            } else {
                "sem baixo".into()
            },
            if s.drums_on { "sim" } else { "não" }
        ),
    ]
}

fn groups_desc(s: &Song) -> String {
    let mut v = Vec::new();
    for (i, &g) in s.groups.iter().enumerate() {
        let end = s.groups.get(i + 1).copied().unwrap_or(s.steps);
        v.push((end - g).to_string());
    }
    v.join("+")
}

// ---------- geradores ----------

/// Escala gerada por algoritmo, sem lista de modos. A tônica recebe quinta justa
/// e uma terça (maior ou menor) sorteada; as outras notas são sorteadas entre os
/// 12 semitons com peso pela consonância com a tônica (série harmônica) e um
/// fator aleatório. Rejeita saltos maiores que 3 semitons e, em escalas com
/// 6 notas, semitons; nas maiores, nunca dois semitons seguidos. Tamanho de 5 a 8 notas. Todas as notas
/// são do temperamento igual, então nada desafina.
fn gen_scale(rng: &mut Rng) -> Vec<i32> {
    // consonância de cada intervalo com a tônica (0 = não usado)
    const CONS: [f64; 12] = [0.0, 0.35, 1.0, 1.2, 1.2, 1.1, 0.3, 0.0, 0.9, 1.0, 0.9, 0.7];
    loop {
        let n = rng.int(5, 8) as usize;
        for _ in 0..300 {
            let mut set = vec![0, 7, if rng.chance(0.5) { 3 } else { 4 }];
            let jit: Vec<f64> = (0..12).map(|_| rng.r(0.15, 1.8)).collect();
            while set.len() < n {
                let w: Vec<f64> = (0..12)
                    .map(|x| {
                        if set.contains(&x) {
                            0.0
                        } else {
                            CONS[x as usize] * jit[x as usize]
                        }
                    })
                    .collect();
                if w.iter().sum::<f64>() <= 0.0 {
                    break;
                }
                set.push(rng.weighted(&w) as i32);
            }
            if set.len() != n {
                continue;
            }
            set.sort();
            let gap = |i: usize| (set[(i + 1) % n] - set[i]).rem_euclid(12);
            let gaps_ok = (0..n).all(|i| gap(i) <= 3 && !(gap(i) == 1 && gap((i + 1) % n) == 1));
            if gaps_ok && valid_degrees(&set).len() >= 2 && valid_degrees(&set).contains(&0) {
                return set;
            }
        }
    }
}

/// Graus cuja tríade é perfeita (maior ou menor, quinta justa).
fn valid_degrees(scale: &[i32]) -> Vec<i32> {
    let n = scale.len() as i32;
    let at = |d: i32| scale[d.rem_euclid(n) as usize] + 12 * d.div_euclid(n);
    (0..n)
        .filter(|&d| matches!(at(d + 2) - at(d), 3 | 4) && at(d + 4) - at(d) == 7)
        .collect()
}

/// Notas do acorde no grau `ch`; a sétima só entra se soar bem (menor ou maior).
fn chord_tones(scale: &[i32], ch: i32, chord4: bool) -> Vec<i32> {
    let n = scale.len() as i32;
    let at = |d: i32| scale[d.rem_euclid(n) as usize] + 12 * d.div_euclid(n);
    let mut v = vec![ch, ch + 2, ch + 4];
    if chord4 && matches!(at(ch + 6) - at(ch), 10 | 11) {
        v.push(ch + 6);
    }
    v
}

/// Compasso: majoritariamente 4/4 (16 passos), com alguns compassos "de verdade"
/// (6/8, 3/4, 2/4, 3+3+2 e raramente 7/8) para variar sem perder o pulso.
fn gen_meter(rng: &mut Rng) -> (usize, Vec<usize>) {
    match rng.weighted(&[0.62, 0.06, 0.12, 0.1, 0.1]) {
        0 => (16, vec![0, 4, 8, 12]),
        1 => (8, vec![0, 4]),
        2 => (12, vec![0, 6]),
        3 => (12, vec![0, 4, 8]),
        _ => (16, vec![0, 6, 12]),
    }
}

/// Tempos principais do compasso (onde o pé bate).
fn beats_of(steps: usize, groups: &[usize]) -> Vec<usize> {
    if steps % 4 == 0 && !(steps == 12 && groups.len() == 2) {
        (0..steps).step_by(4).collect()
    } else {
        groups.to_vec()
    }
}

/// Progressão: só graus com tríade perfeita; começa na tônica e anda por
/// quartas/quintas e segundas/terças (movimentos que soam naturais).
fn gen_prog(rng: &mut Rng, scale: &[i32]) -> Vec<i32> {
    let n = scale.len() as i32;
    let valid = valid_degrees(scale);
    let len = [2usize, 4, 4, 4, 4, 8][rng.below(6)];
    let (wf, ws, wr) = (rng.r(1.5, 4.0), rng.r(0.8, 2.0), rng.r(0.0, 0.5));
    let mut p = vec![0i32];
    while p.len() < len {
        let cur = *p.last().unwrap();
        let ws_: Vec<f64> = valid
            .iter()
            .map(|&d| {
                let mv = (scale[d as usize] - scale[cur as usize]).rem_euclid(12);
                match mv {
                    0 => wr,
                    5 | 7 => wf,
                    2 | 3 | 4 | 8 | 9 => ws,
                    _ => 0.25,
                }
            })
            .collect();
        p.push(valid[rng.weighted(&ws_)]);
    }
    // fecha o ciclo preparando a volta à tônica (dominante), quando existir
    if len >= 4 && rng.chance(0.6) {
        if let Some(&d) = valid.iter().find(|&&d| scale[d as usize] == 7) {
            *p.last_mut().unwrap() = d;
        }
    }
    if len > 1 && p.iter().all(|&x| x == p[0]) {
        p[1] = valid.iter().copied().find(|&d| d != p[0]).unwrap_or(p[0]);
    }
    let _ = n;
    p
}

struct MelCfg {
    s: usize,
    n: i32,
    groups: Vec<usize>,
    density: f64,
    rest: f64,
    leap: f64,
    rep: f64,
    lo: i32,
    hi: i32,
    chord4: bool,
    scale: Vec<i32>,
}

type Rhythm = Vec<(usize, usize, bool)>;

fn gen_rhythm(rng: &mut Rng, c: &MelCfg, density: f64, cadence: bool) -> Rhythm {
    let target = 1.0 + (1.0 - density) * 4.0;
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < c.s {
        // só durações musicais: semicolcheia, colcheia, pontuada, semínima, ...
        let ds: Vec<usize> = [1usize, 2, 3, 4, 6, 8]
            .into_iter()
            .filter(|&d| d <= c.s - pos)
            .collect();
        let ws: Vec<f64> = ds
            .iter()
            .map(|&d| {
                let mut w = (-((d as f64 - target) / (0.6 * target + 0.5)).powi(2)).exp();
                if d >= 2 && pos % 2 == 1 {
                    w *= 0.05; // notas longas começam em tempos/colcheias, não no "e" da semicolcheia
                }
                if d == 3 {
                    w *= 0.6;
                }
                if pos + d == c.s || c.groups.contains(&(pos + d)) || (pos + d) % 4 == 0 {
                    w *= 2.5;
                }
                w
            })
            .collect();
        let d = ds[rng.weighted(&ws)];
        let rest = pos > 0 && !cadence && rng.chance(c.rest);
        out.push((pos, d, rest));
        pos += d;
    }
    out
}

fn gen_contour(rng: &mut Rng, c: &MelCfg, len: usize) -> Vec<i32> {
    (0..len)
        .map(|k| {
            if k == 0 {
                return 0;
            }
            let sign = if rng.chance(0.5) { 1 } else { -1 };
            if rng.chance(c.leap) {
                sign * rng.int(2, 4)
            } else if rng.chance(c.rep) {
                0
            } else {
                sign
            }
        })
        .collect()
}

fn reflect(x: i32, lo: i32, hi: i32) -> i32 {
    let y = if x < lo {
        lo + (lo - x)
    } else if x > hi {
        hi - (x - hi)
    } else {
        x
    };
    y.clamp(lo, hi)
}

fn snap(cur: i32, tones: &[i32], n: i32, lo: i32, hi: i32) -> i32 {
    for d in 0..=3 {
        for c in [cur - d, cur + d] {
            if c >= lo && c <= hi && tones.contains(&c.rem_euclid(n)) {
                return c;
            }
        }
    }
    cur
}

fn gen_phrase(rng: &mut Rng, c: &MelCfg, chords: &[i32]) -> Vec<Note> {
    let bars = chords.len();
    let ntypes = rng.int(2, 4) as usize;
    let types: Vec<(Rhythm, Vec<i32>)> = (0..ntypes)
        .map(|_| {
            let r = gen_rhythm(rng, c, c.density, false);
            let k = gen_contour(rng, c, r.len());
            (r, k)
        })
        .collect();
    let cad_r = gen_rhythm(rng, c, c.density * 0.45, true);
    let cad_k = gen_contour(rng, c, cad_r.len());
    let mut layout = vec![0usize];
    for _ in 1..bars - 1 {
        let next = if rng.chance(0.45) {
            layout[rng.below(layout.len())]
        } else {
            rng.below(ntypes)
        };
        layout.push(next);
    }
    let mut notes = Vec::new();
    let mut cur = c.lo + rng.below(((c.hi - c.lo) / 2 + 1) as usize) as i32;
    for bar in 0..bars {
        let last_bar = bar == bars - 1;
        let (rhy, con) = if last_bar {
            (&cad_r, &cad_k)
        } else {
            (&types[layout[bar]].0, &types[layout[bar]].1)
        };
        let ch = chords[bar];
        let tones: Vec<i32> = chord_tones(&c.scale, ch, c.chord4)
            .iter()
            .map(|d| d.rem_euclid(c.n))
            .collect();
        for (k, &(st, len, rest)) in rhy.iter().enumerate() {
            cur = reflect(cur + con[k], c.lo, c.hi);
            let strong = c.groups.contains(&st) || len >= 3 || (last_bar && k + 1 == rhy.len());
            if strong {
                cur = snap(cur, &tones, c.n, c.lo, c.hi);
            }
            if !rest {
                notes.push(Note {
                    start: bar * c.s + st,
                    len,
                    idx: cur,
                });
            }
        }
    }
    notes
}

fn gen_kit(rng: &mut Rng, steps: usize, groups: &[usize], energy: f64) -> Kit {
    let beats = beats_of(steps, groups);
    let nb = beats.len();
    let four_floor = nb == 4 && rng.chance(0.25);
    let ks = rng.r(0.05, 0.35); // sincopas do bumbo
    let ghost = rng.r(0.0, 0.1);
    let div = if energy > 0.7 {
        [1usize, 2, 2][rng.below(3)]
    } else if energy > 0.35 {
        2
    } else {
        [2usize, 4][rng.below(2)]
    };
    let halftime = nb == 4 && !four_floor && energy < 0.6 && rng.chance(0.35);
    let perc_on = rng.chance(0.5);
    let mut kick = vec![0.0; steps];
    let mut snare = vec![0.0; steps];
    let mut hat = vec![0.0; steps];
    let mut perc = vec![0.0; steps];

    // caixa no contratempo: 2 e 4 em 4/4, 2 em 6/8 e 2/4, 2 e 3 na valsa
    match nb {
        2 => snare[beats[1]] = 0.9,
        3 => {
            snare[beats[1]] = 0.8;
            snare[beats[2]] = 0.6;
        }
        _ if halftime => snare[beats[2]] = 0.9,
        _ => {
            for i in (1..nb).step_by(2) {
                snare[beats[i]] = 0.9;
            }
        }
    }
    kick[0] = 1.0;
    for (i, &b) in beats.iter().enumerate().skip(1) {
        if snare[b] > 0.0 {
            continue;
        }
        if four_floor
            || (nb == 4 && i == 2 && rng.chance(0.85))
            || (halftime && i == 3 && rng.chance(0.3))
            || (nb != 4 && rng.chance(0.4))
        {
            kick[b] = 0.8;
        }
    }
    for &b in &beats {
        for (off, p) in [(2usize, ks), (3, ks * 0.4)] {
            let s = b + off;
            if s < steps
                && snare[s] == 0.0
                && kick[s] == 0.0
                && !beats.contains(&s)
                && rng.chance(p)
            {
                kick[s] = 0.6;
            }
        }
    }
    for s in 0..steps {
        if s % 2 == 1 && snare[s] == 0.0 && kick[s] == 0.0 && rng.chance(ghost) {
            snare[s] = 0.2;
        }
        if s % div == 0 {
            hat[s] = if beats.contains(&s) {
                0.65
            } else if s % 2 == 0 {
                0.42
            } else {
                0.25
            };
        }
        if perc_on
            && s % 2 == 0
            && kick[s] == 0.0
            && snare[s] == 0.0
            && !beats.contains(&s)
            && rng.chance(0.2)
        {
            perc[s] = 0.5;
        }
    }
    Kit {
        kick,
        snare,
        hat,
        perc,
        k_f0: rng.r(90.0, 190.0),
        k_f1: rng.r(38.0, 70.0),
        k_pd: rng.r(18.0, 50.0),
        k_len: rng.r(0.18, 0.5),
        s_hp: rng.r(0.15, 0.6),
        s_tone: rng.r(0.0, 0.6),
        s_tf: rng.r(150.0, 260.0),
        s_len: rng.r(0.08, 0.28),
        h_hp: rng.r(0.7, 0.97),
        h_len: rng.r(0.02, 0.09),
        p_f: rng.r(250.0, 900.0),
    }
}

pub fn compose(rng: &mut Rng) -> Song {
    let energy = rng.f();
    let root = 45 + rng.below(12) as i32;
    let scale = gen_scale(rng);
    let n = scale.len() as i32;
    let (steps, groups) = gen_meter(rng);
    let bpm = (74.0 + energy * 50.0 + rng.r(-6.0, 6.0)).round();
    let swing = if energy < 0.6 && rng.chance(0.35) {
        rng.r(0.05, 0.2)
    } else {
        0.0
    };
    let prog = gen_prog(rng, &scale);
    let l = prog.len();
    let sec_len = l * 4usize.div_ceil(l);
    let chord4 = rng.chance(0.45);
    let voice_oct = rng.int(0, 1);

    // camadas existentes
    let drums_on = rng.chance(0.85);
    let bass_on = rng.chance(0.9);
    let mut pad_on = rng.chance(0.6);
    let arp_on = rng.chance(0.55);
    let comp_on = rng.chance(0.5);
    if !pad_on && !arp_on && !comp_on {
        pad_on = true;
    }

    let kit = gen_kit(rng, steps, &groups, energy);
    let beats = beats_of(steps, &groups);

    // baixo preso ao bumbo: toca onde o bumbo toca, mais alguns tempos e colcheias
    let bb = rng.r(0.4, 0.9);
    let bo = rng.r(0.0, 0.25);
    let bw = [1.0, rng.r(0.0, 0.4), rng.r(0.0, 0.5)];
    let mut ons: Vec<usize> = Vec::new();
    for st in 0..steps {
        let hit = st == 0
            || (kit.kick[st] > 0.0 && rng.chance(0.9))
            || (beats.contains(&st) && rng.chance(bb))
            || (st % 2 == 0 && rng.chance(bo));
        if hit {
            ons.push(st);
        }
    }
    let mut bass_pat: Vec<(usize, usize, u8)> = Vec::new();
    for (i, &st) in ons.iter().enumerate() {
        let end = ons.get(i + 1).copied().unwrap_or(steps);
        let kind = if st == 0 { 0 } else { rng.weighted(&bw) as u8 };
        bass_pat.push((st, end - st, kind));
    }

    // acordes: nos tempos, nos contratempos (colcheias) ou sincopado
    let style = rng.below(3);
    let mut cons: Vec<usize> = Vec::new();
    for st in 0..steps {
        let on_beat = beats.contains(&st);
        let off8 = st % 2 == 0 && !on_beat;
        let hit = match style {
            0 => on_beat,
            1 => off8,
            _ => st == 0 || (on_beat && rng.chance(0.6)) || (off8 && rng.chance(0.35)),
        };
        if hit {
            cons.push(st);
        }
    }
    if cons.is_empty() {
        cons.push(0);
    }
    let comp_pat: Vec<(usize, usize)> = cons
        .iter()
        .enumerate()
        .map(|(i, &st)| {
            let end = cons.get(i + 1).copied().unwrap_or(steps);
            (st, ((end - st) as f64 * rng.r(0.4, 0.9)).ceil() as usize)
        })
        .collect();
    let arp_rate = if energy > 0.6 {
        [1usize, 2, 2][rng.below(3)]
    } else {
        [2usize, 2, 4][rng.below(3)]
    };
    let alen = rng.int(3, 8) as usize;
    let arp_pat: Vec<usize> = (0..alen)
        .map(|_| rng.below(if chord4 { 5 } else { 4 }))
        .collect();

    let lo = n + rng.int(0, 2);
    let cfg = MelCfg {
        s: steps,
        n,
        groups: groups.clone(),
        density: (0.15 + 0.7 * energy + rng.r(-0.15, 0.15)).clamp(0.1, 0.9),
        rest: rng.r(0.0, 0.3),
        leap: rng.r(0.05, 0.35),
        rep: rng.r(0.0, 0.3),
        lo,
        hi: lo + rng.int(5, n + 1),
        chord4,
        scale: scale.clone(),
    };
    let nph = rng.int(2, 3) as usize;
    let chords_sec: Vec<i32> = (0..sec_len).map(|b| prog[b % l]).collect();
    let phrases: Vec<Vec<Note>> = (0..nph)
        .map(|_| gen_phrase(rng, &cfg, &chords_sec))
        .collect();

    let lead = Timbre::random(rng, Role::Lead);
    let pad = Timbre::random(rng, Role::Pad);
    let bass = Timbre::random(rng, Role::Bass);
    let arp = Timbre::random(rng, Role::Arp);
    let comp = Timbre::random(rng, Role::Comp);
    let mix = [
        rng.r(0.8, 1.3),
        rng.r(0.7, 1.3),
        rng.r(0.8, 1.2),
        rng.r(0.7, 1.4),
        rng.r(0.7, 1.4),
    ];

    let fl = rng.int(2, 4) as usize;
    let form_seq: Vec<usize> = (0..fl).map(|_| rng.below(nph)).collect();
    let mod_semi = if rng.chance(0.35) {
        [2, 5][rng.below(2)]
    } else {
        0
    };
    let break_p = rng.r(0.0, 0.3);

    let wet = (rng.r(0.2, 0.9) * (1.2 - 0.5 * energy)) as f32;
    let room = rng.r(0.5, 1.8) as f32;
    let echo = if rng.chance(0.5) {
        Some((rng.int(2, 7) as usize, rng.r(0.25, 0.55)))
    } else {
        None
    };
    let lp = if rng.chance(0.35) {
        Some((1.0 - (-2.0 * PI * rng.r(2500.0, 9000.0) / SR as f64).exp()) as f32)
    } else {
        None
    };
    let vinyl = if rng.chance(0.25) {
        rng.r(0.3, 1.0)
    } else {
        0.0
    };

    Song {
        root,
        scale,
        bpm,
        swing,
        steps,
        groups,
        prog,
        sec_len,
        chord4,
        voice_oct,
        bass_on,
        bass_pat,
        pad_on,
        arp_on,
        arp_pat,
        arp_rate,
        comp_on,
        comp_pat,
        drums_on,
        kit,
        phrases,
        lead,
        pad,
        bass,
        arp,
        comp,
        mix,
        lead_pan: rng.r(-0.25, 0.25),
        arp_pan: rng.r(0.1, 0.5),
        form_seq,
        mod_semi,
        break_p,
        wet,
        room,
        echo,
        lp,
        vinyl,
    }
}

// ---------- síntese ----------

pub struct Mix {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

// ruído determinístico por amostra (não consome o RNG da música)
pub fn rng_noise(i: usize) -> f64 {
    let mut z = (i as u64).wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Soma de harmônicos de fase `p`. Sem inarmonicidade usa rotação (1 sin/cos por amostra).
fn partials(p: f64, harm: &[f64], bd: f64, t: f64, inharm: f64) -> f64 {
    if inharm > 0.0 {
        return harm
            .iter()
            .enumerate()
            .map(|(i, &a)| {
                let k = (i + 1) as f64;
                a * (-bd * (k - 1.0) * t).exp() * (p * k * (1.0 + inharm * k * k).sqrt()).sin()
            })
            .sum();
    }
    let (sn, cs) = p.sin_cos();
    let (mut s, mut c) = (sn, cs);
    let r = if bd > 0.0 { (-bd * t).exp() } else { 1.0 };
    let mut w = 1.0;
    let mut acc = 0.0;
    for &a in harm {
        acc += a * w * s;
        w *= r;
        let ns = s * cs + c * sn;
        c = c * cs - s * sn;
        s = ns;
    }
    acc
}

pub fn voice(m: &mut Mix, start: f64, dur: f64, freq: f64, amp: f64, pan: f64, tb: &Timbre) {
    let total = dur + tb.rel * 1.6;
    let s0 = (start * SR as f64).max(0.0) as usize;
    let n = (total * SR as f64) as usize;
    let (gl, gr) = ((1.0 - pan).sqrt() as f32, (1.0 + pan).sqrt() as f32);
    let maxk = tb.harm.len().min(((11000.0 / freq) as usize).max(1));
    let harm = &tb.harm[..maxk];
    let energy: f64 = harm.iter().map(|a| a * a).sum::<f64>().sqrt().max(0.2);
    let osc = if tb.detune > 0.0 { 0.5 } else { 1.0 };
    let norm = 0.8 / energy * osc;
    let (mut ph, mut ph2) = (0.0, 0.0);
    for i in 0..n {
        if s0 + i >= m.l.len() {
            break;
        }
        let t = i as f64 / SR as f64;
        let mut env = if t < tb.atk {
            t / tb.atk
        } else {
            (-tb.decay * (t - tb.atk)).exp()
        };
        if t > dur {
            env *= (-(t - dur) / tb.rel * 4.0).exp();
        }
        let vib = 1.0 + tb.vib_depth * (2.0 * PI * tb.vib_rate * t).sin() * (t / 0.3).min(1.0);
        ph += 2.0 * PI * freq * vib / SR as f64;
        let pm = if tb.fm_index > 0.0 {
            tb.fm_index * (-tb.fm_decay * t).exp() * (tb.fm_ratio * ph).sin()
        } else {
            0.0
        };
        let mut s = partials(ph + pm, harm, tb.bright_decay, t, tb.inharm);
        if tb.detune > 0.0 {
            ph2 += 2.0 * PI * freq * (1.0 + tb.detune) * vib / SR as f64;
            s += partials(ph2 + pm, harm, tb.bright_decay, t, tb.inharm);
        }
        if tb.noise > 0.0 {
            s += (rng_noise(s0 + i) - 0.5) * tb.noise * energy * 4.0;
        }
        let v = (s * norm * env * amp) as f32;
        m.l[s0 + i] += v * gl;
        m.r[s0 + i] += v * gr;
    }
}

pub fn kick(m: &mut Mix, start: f64, amp: f64, k: &Kit) {
    let s0 = (start * SR as f64) as usize;
    let n = (k.k_len * SR as f64) as usize;
    let mut ph = 0.0;
    for i in 0..n {
        if s0 + i >= m.l.len() {
            break;
        }
        let t = i as f64 / SR as f64;
        let f = k.k_f1 + (k.k_f0 - k.k_f1) * (-t * k.k_pd).exp();
        ph += 2.0 * PI * f / SR as f64;
        let v = (ph.sin() * (-t * 5.0 / k.k_len).exp() * amp) as f32;
        m.l[s0 + i] += v;
        m.r[s0 + i] += v;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn noise_hit(
    m: &mut Mix,
    rng: &mut Rng,
    start: f64,
    len: f64,
    amp: f64,
    hp: f64,
    tone: f64,
    tone_f: f64,
    pan: f64,
) {
    let s0 = (start * SR as f64) as usize;
    let n = (len * SR as f64) as usize;
    let mut prev = 0.0;
    let (gl, gr) = ((1.0 - pan).sqrt(), (1.0 + pan).sqrt());
    for i in 0..n {
        if s0 + i >= m.l.len() {
            break;
        }
        let t = i as f64 / SR as f64;
        let w = rng.f() * 2.0 - 1.0;
        let hpv = w - prev; // passa-altas simples
        prev += (w - prev) * hp;
        let body = (2.0 * PI * tone_f * t).sin() * tone;
        let v = ((hpv + body) * (-t / len * 6.0).exp() * amp) as f32;
        m.l[s0 + i] += v * gl as f32;
        m.r[s0 + i] += v * gr as f32;
    }
}

pub fn reverb(m: &mut Mix, wet: f32, room: f32) {
    fn comb(x: &[f32], delay: usize, fb: f32) -> Vec<f32> {
        let mut y = x.to_vec();
        for i in delay..y.len() {
            y[i] += y[i - delay] * fb;
        }
        y
    }
    fn allpass(x: &[f32], d: usize, g: f32) -> Vec<f32> {
        let mut y = vec![0.0; x.len()];
        for i in 0..x.len() {
            let xd = if i >= d { x[i - d] } else { 0.0 };
            let yd = if i >= d { y[i - d] } else { 0.0 };
            y[i] = -g * x[i] + xd + g * yd;
        }
        y
    }
    let fb = (0.62 + 0.14 * room).min(0.88);
    for (ch, off) in [(0usize, 0usize), (1, 23)] {
        let src = if ch == 0 { &m.l } else { &m.r };
        let mut acc = vec![0.0f32; src.len()];
        for d in [1557.0f32, 1617.0, 1491.0, 1422.0] {
            let c = comb(src, (d * room) as usize + off, fb);
            for (a, v) in acc.iter_mut().zip(c) {
                *a += v * 0.25;
            }
        }
        let acc = allpass(&allpass(&acc, 225 + off, 0.5), 556 + off, 0.5);
        let dst = if ch == 0 { &mut m.l } else { &mut m.r };
        for (d, a) in dst.iter_mut().zip(acc) {
            *d += a * wet * 0.35;
        }
    }
}

// ---------- render ----------

struct Sec {
    phrase: usize,
    up: i32,
    pad: bool,
    bass: bool,
    arp: bool,
    comp: bool,
    drums: bool,
    lead: bool,
    lead_up: bool,
}

fn build_form(song: &Song, n_sec: usize, rng: &mut Rng) -> Vec<Sec> {
    let mut v = Vec::new();
    let mod_from = n_sec * 2 / 3;
    for i in 0..n_sec {
        let intro = i == 0 && n_sec > 2;
        let outro = i == n_sec - 1 && n_sec > 2;
        let phrase = if intro || outro {
            0
        } else {
            song.form_seq[(i.saturating_sub(1)) % song.form_seq.len()]
        };
        let brk = !intro && !outro && i > 1 && rng.chance(song.break_p);
        let up = if song.mod_semi != 0 && i >= mod_from && n_sec >= 4 {
            song.mod_semi
        } else {
            0
        };
        let (pad, bass, arp, comp, drums, lead) = if intro {
            let p = rng.chance(0.6);
            (
                song.pad_on && (p || !song.arp_on),
                song.bass_on && rng.chance(0.4),
                song.arp_on && !p,
                song.comp_on && rng.chance(0.3),
                false,
                rng.chance(0.15),
            )
        } else if outro {
            (
                song.pad_on,
                song.bass_on && rng.chance(0.5),
                song.arp_on,
                false,
                false,
                true,
            )
        } else {
            (
                song.pad_on && rng.chance(0.92),
                song.bass_on && !brk,
                song.arp_on && rng.chance(0.9),
                song.comp_on && rng.chance(0.9),
                song.drums_on && !brk && (i >= 2 || n_sec <= 2 || rng.chance(0.5)),
                !brk || rng.chance(0.5),
            )
        };
        let chorus = phrase > 0 && !intro && !outro;
        v.push(Sec {
            phrase,
            up,
            pad,
            bass,
            arp,
            comp,
            drums,
            lead,
            lead_up: chorus && rng.chance(0.4),
        });
    }
    v
}

/// Decide (de forma estável pela seed) se o fim da seção ganha uma virada de caixa.
fn fill_roll(song: &Song, bar: usize) -> bool {
    rng_noise(bar.wrapping_mul(31).wrapping_add(song.bpm as usize)) < 0.6
}

pub fn render(song: &Song, bars: usize, rng: &mut Rng) -> Mix {
    let step = 60.0 / song.bpm / 4.0;
    let s = song.steps;
    let bar_len = step * s as f64;
    let tail = 4.0;
    let total = ((bars as f64 * bar_len + tail) * SR as f64) as usize;
    let mut m = Mix {
        l: vec![0.0; total],
        r: vec![0.0; total],
    };
    let mut lead_bus = Mix {
        l: vec![0.0; total],
        r: vec![0.0; total],
    };
    let n = song.n();
    let n_sec = bars / song.sec_len;
    let form = build_form(song, n_sec, rng);
    let at = |bar: usize, st: usize| {
        (bar * s + st) as f64 * step + if st % 2 == 1 { song.swing * step } else { 0.0 }
    };
    let tones = |ch: i32| chord_tones(&song.scale, ch, song.chord4);

    for bar in 0..bars {
        let si = bar / song.sec_len;
        let in_sec = bar % song.sec_len;
        let sec = &form[si];
        let ch = song.prog[in_sec % song.prog.len()];
        let last_bar = bar == bars - 1;
        let up = sec.up;
        let t0 = at(bar, 0);

        if sec.pad {
            for (k, &d) in tones(ch).iter().enumerate() {
                let pan = (k as f64 - 1.5) * 0.12;
                voice(
                    &mut m,
                    t0,
                    bar_len * 0.98,
                    hz(pitch(song, d + n + song.voice_oct * n, up)),
                    0.075 * song.mix[1],
                    pan,
                    &song.pad,
                );
            }
        }
        if sec.comp {
            for &(st, len) in &song.comp_pat {
                let t = at(bar, st) + rng.r(0.0, 0.006);
                for (k, &d) in tones(ch).iter().enumerate() {
                    voice(
                        &mut m,
                        t,
                        len as f64 * step * 0.95,
                        hz(pitch(song, d + n, up)),
                        0.06 * song.mix[4],
                        (k as f64 - 1.0) * 0.18,
                        &song.comp,
                    );
                }
            }
        }
        if sec.bass {
            for &(st, len, kind) in &song.bass_pat {
                let idx = match kind {
                    0 => ch - n,
                    1 => ch + 4 - n,
                    _ => ch,
                };
                voice(
                    &mut m,
                    at(bar, st),
                    len as f64 * step * 0.9,
                    hz(pitch(song, idx, up)),
                    0.26 * song.mix[2],
                    0.0,
                    &song.bass,
                );
            }
        }
        if sec.arp {
            let t = tones(ch);
            let mut notes = t.clone();
            notes.push(ch + n);
            for k in 0..s / song.arp_rate {
                let d = notes[song.arp_pat[k % song.arp_pat.len()] % notes.len()];
                let pan = if k % 2 == 0 {
                    -song.arp_pan
                } else {
                    song.arp_pan
                };
                voice(
                    &mut m,
                    at(bar, k * song.arp_rate),
                    song.arp_rate as f64 * step * 1.5,
                    hz(pitch(song, d + n, up)),
                    0.07 * song.mix[3],
                    pan,
                    &song.arp,
                );
            }
        }
        if sec.drums && !last_bar {
            let k = &song.kit;
            let fill =
                in_sec == song.sec_len - 1 && si + 1 < n_sec && s >= 8 && fill_roll(song, bar);
            let fill_from = s - 4;
            if in_sec == 0 && si > 0 {
                noise_hit(&mut m, rng, t0, 1.4, 0.07, 0.92, 0.0, 0.0, 0.25); // prato de ataque
            }
            for st in 0..s {
                let t = at(bar, st) + rng.r(0.0, 0.004);
                let v = rng.r(0.9, 1.0);
                let in_fill = fill && st >= fill_from;
                if k.kick[st] > 0.0 && !(in_fill && st != fill_from) {
                    kick(&mut m, t, 0.5 * k.kick[st] * v, k);
                }
                if in_fill {
                    let x = (st - fill_from) as f64 / 3.0;
                    noise_hit(
                        &mut m,
                        rng,
                        t,
                        k.s_len,
                        (0.1 + 0.08 * x) * v,
                        k.s_hp,
                        k.s_tone,
                        k.s_tf,
                        0.0,
                    );
                    continue;
                }
                if k.snare[st] > 0.0 {
                    noise_hit(
                        &mut m,
                        rng,
                        t,
                        k.s_len,
                        0.14 * k.snare[st] * v,
                        k.s_hp,
                        k.s_tone,
                        k.s_tf,
                        0.0,
                    );
                }
                if k.hat[st] > 0.0 {
                    noise_hit(
                        &mut m,
                        rng,
                        t,
                        k.h_len,
                        0.07 * k.hat[st] * v,
                        k.h_hp,
                        0.0,
                        0.0,
                        if st % 2 == 0 { 0.3 } else { -0.3 },
                    );
                }
                if k.perc[st] > 0.0 {
                    noise_hit(
                        &mut m,
                        rng,
                        t,
                        0.05,
                        0.1 * k.perc[st] * v,
                        0.5,
                        0.8,
                        k.p_f,
                        0.4,
                    );
                }
            }
        }
        if sec.lead {
            let phrase = &song.phrases[sec.phrase];
            let final_bar = last_bar;
            for (ni, note) in phrase
                .iter()
                .enumerate()
                .filter(|(_, x)| x.start / s == in_sec)
            {
                let mut idx = note.idx + if sec.lead_up { n } else { 0 };
                let mut len = note.len;
                if final_bar && ni + 1 == phrase.len()
                    || (final_bar && note.start % s == 0 && note.len >= s / 2)
                {
                    idx = (idx as f64 / n as f64).round() as i32 * n; // fecha na tônica
                    len = s;
                }
                let t = at(bar, note.start % s) + rng.r(0.0, 0.008);
                voice(
                    &mut lead_bus,
                    t,
                    len as f64 * step * 0.95,
                    hz(pitch(song, idx, up)),
                    0.2 * song.mix[0] * rng.r(0.9, 1.0),
                    song.lead_pan,
                    &song.lead,
                );
            }
        }
    }
    // acorde final de tônica
    let end = bars as f64 * bar_len;
    let up_end = form.last().map(|x| x.up).unwrap_or(0);
    for k in [0, 2, 4] {
        voice(
            &mut m,
            end,
            2.5,
            hz(pitch(song, k + n, up_end)),
            0.07,
            0.0,
            &song.pad,
        );
    }
    if song.bass_on {
        voice(
            &mut m,
            end,
            2.5,
            hz(pitch(song, -n, up_end)),
            0.2,
            0.0,
            &song.bass,
        );
    }
    // eco no canal da melodia
    if let Some((d, fb)) = song.echo {
        let ds = ((d as f64 * step) * SR as f64) as usize;
        for (ch, off) in [(0usize, 0usize), (1, ds / 7)] {
            let b = if ch == 0 {
                &mut lead_bus.l
            } else {
                &mut lead_bus.r
            };
            let dd = ds + off;
            for i in dd..b.len() {
                b[i] += b[i - dd] * fb as f32;
            }
        }
    }
    for i in 0..total {
        m.l[i] += lead_bus.l[i];
        m.r[i] += lead_bus.r[i];
    }
    m
}

pub fn finish(m: &mut Mix, song: &Song) {
    reverb(m, song.wet, song.room);
    if let Some(a) = song.lp {
        for b in [&mut m.l, &mut m.r] {
            let mut y = 0.0f32;
            for x in b.iter_mut() {
                y += a * (*x - y);
                *x = y;
            }
        }
    }
    let peak =
        m.l.iter()
            .chain(m.r.iter())
            .fold(0.0f32, |a, &b| a.max(b.abs()))
            .max(1e-6);
    let g = 0.89 / peak;
    let n = m.l.len();
    let fade = SR * 3;
    for i in 0..n {
        let f = if i + fade > n {
            (n - i) as f32 / fade as f32
        } else {
            1.0
        };
        let fi = if i < SR / 4 {
            i as f32 / (SR / 4) as f32
        } else {
            1.0
        };
        let mut pop = 0.0f32;
        if song.vinyl > 0.0 {
            pop += ((rng_noise(i + 13) - 0.5) * 0.004 * song.vinyl) as f32;
        }
        m.l[i] = m.l[i] * g * f * fi + pop * f;
        m.r[i] = m.r[i] * g * f * fi + pop * f;
    }
}

// ---------- API para WebAssembly (sem wasm-bindgen: funções C simples) ----------

/// Compõe, renderiza e devolve (música, descrição em JSON).
pub fn make(word: &str, bars: usize) -> (Mix, String) {
    let mut rng = Rng(seed_from_word(word));
    let song = compose(&mut rng);
    let bars = song.fit_bars(bars);
    let mut m = render(&song, bars, &mut rng);
    finish(&mut m, &song);
    let notes: Vec<String> = song.phrases[0]
        .iter()
        .map(|n| format!("[{},{},{}]", n.start, n.len, midi_of(&song, n.idx) as i32))
        .collect();
    let json = format!(
        "{{\"seed\":\"{:016x}\",\"tom\":\"{}\",\"modo\":\"{}\",\"bpm\":{},\"compassos\":{},\"compasso\":\"{} passos ({})\",\"graus\":[{}],\"melodia\":\"{}\",\"acordes\":\"{}\",\"arpejo\":\"{}\",\"passos\":{},\"porcompasso\":{},\"frase\":[{}]}}",
        seed_from_word(word),
        NOTE_NAMES[(song.root % 12) as usize],
        scale_name(&song),
        song.bpm as i32,
        bars,
        song.steps,
        groups_desc(&song),
        song.prog
            .iter()
            .map(|d| (d + 1).to_string())
            .collect::<Vec<_>>()
            .join(","),
        song.lead.describe(),
        if song.pad_on {
            song.pad.describe()
        } else if song.comp_on {
            song.comp.describe()
        } else {
            "sem acordes sustentados".into()
        },
        if song.arp_on {
            song.arp.describe()
        } else {
            "sem arpejo".into()
        },
        song.sec_len * song.steps,
        song.steps,
        notes.join(",")
    );
    (m, json)
}
#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;
    use std::sync::Mutex;

    struct State {
        input: Vec<u8>,
        pcm: Vec<f32>,
        info: String,
    }
    static STATE: Mutex<State> = Mutex::new(State {
        input: Vec::new(),
        pcm: Vec::new(),
        info: String::new(),
    });

    /// Reserva `n` bytes para o JS escrever a palavra (UTF-8).
    #[unsafe(no_mangle)]
    pub extern "C" fn input_ptr(n: usize) -> *mut u8 {
        let mut s = STATE.lock().unwrap();
        s.input = vec![0; n];
        s.input.as_mut_ptr()
    }
    /// Gera a música; devolve o nº de frames estéreo. Amostras intercaladas L,R em `pcm_ptr`.
    #[unsafe(no_mangle)]
    pub extern "C" fn generate(bars: usize) -> usize {
        let mut s = STATE.lock().unwrap();
        let word = String::from_utf8_lossy(&s.input).to_string();
        let (m, json) = make(&word, bars);
        let mut pcm = Vec::with_capacity(m.l.len() * 2);
        for i in 0..m.l.len() {
            pcm.push(m.l[i]);
            pcm.push(m.r[i]);
        }
        s.pcm = pcm;
        s.info = json;
        m.l.len()
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn pcm_ptr() -> *const f32 {
        STATE.lock().unwrap().pcm.as_ptr()
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn info_ptr() -> *const u8 {
        STATE.lock().unwrap().info.as_ptr()
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn info_len() -> usize {
        STATE.lock().unwrap().info.len()
    }
}
