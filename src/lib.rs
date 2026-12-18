use std::f64::consts::PI;

pub const SR: usize = 44100;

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
    fn pick<'a, T>(&mut self, s: &'a [T]) -> &'a T {
        &s[self.below(s.len())]
    }
}

// ---------- teoria musical ----------

pub const MODES: [(&str, [i32; 7]); 5] = [
    ("maior (jônio)", [0, 2, 4, 5, 7, 9, 11]),
    ("menor natural", [0, 2, 3, 5, 7, 8, 10]),
    ("dórico", [0, 2, 3, 5, 7, 9, 10]),
    ("mixolídio", [0, 2, 4, 5, 7, 9, 10]),
    ("lídio", [0, 2, 4, 6, 7, 9, 11]),
];
pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

// progressões (graus da escala, base 0) de 4 compassos — todas clássicas
pub const PROGRESSIONS: [[i32; 4]; 8] = [
    [0, 4, 5, 3], // I V vi IV
    [0, 5, 3, 4], // I vi IV V
    [5, 3, 0, 4], // vi IV I V
    [0, 3, 4, 3], // I IV V IV
    [0, 2, 5, 4], // I iii vi V
    [1, 4, 0, 0], // ii V I I
    [0, 6, 5, 4], // descendente
    [0, 3, 5, 4], // I IV vi V
];

// ritmos de melodia em colcheias dentro de um compasso: (início, duração)
pub const RHYTHMS: [&[(usize, usize)]; 8] = [
    &[(0, 2), (2, 2), (4, 2), (6, 2)],
    &[(0, 3), (3, 1), (4, 2), (6, 2)],
    &[(0, 4), (4, 2), (6, 2)],
    &[(0, 2), (2, 1), (3, 1), (4, 4)],
    &[(0, 1), (1, 1), (2, 2), (4, 3), (7, 1)],
    &[(0, 6), (6, 2)],
    &[(0, 2), (2, 2), (4, 4)],
    &[(0, 3), (3, 3), (6, 2)],
];

#[derive(Clone, Copy)]
pub struct Note {
    pub start: usize, // em colcheias desde o início da frase
    pub len: usize,
    pub idx: i32, // índice na escala (7 = uma oitava acima)
}

pub struct Song {
    pub root: i32,
    pub scale: [i32; 7],
    pub bpm: f64,
    pub prog: [i32; 4],
    pub bass_pat: Vec<usize>,
    pub arp_pat: [usize; 8],
    pub kick: [bool; 8],
    pub phrase_a: Vec<Note>,
    pub phrase_b: Vec<Note>,
    pub lead: Inst,
    pub pad: Inst,
    pub arp: Inst,
}

pub fn midi_of(s: &Song, idx: i32) -> f64 {
    let oct = idx.div_euclid(7);
    let step = idx.rem_euclid(7) as usize;
    (s.root + 12 * oct + s.scale[step]) as f64
}
pub fn hz(m: f64) -> f64 {
    440.0 * 2f64.powf((m - 69.0) / 12.0)
}

pub fn gen_phrase(rng: &mut Rng, prog: &[i32; 4], resolve: bool) -> Vec<Note> {
    let mut notes = Vec::new();
    let mut cur: i32 = 9 + *rng.pick(&[0, 2, 4]);
    for bar in 0..4 {
        let chord = prog[bar];
        let tones = [chord.rem_euclid(7), (chord + 2).rem_euclid(7), (chord + 4).rem_euclid(7)];
        let rhythm = if bar == 3 {
            // último compasso: notas longas para "respirar"
            *rng.pick(&[RHYTHMS[2], RHYTHMS[5], RHYTHMS[6]])
        } else {
            *rng.pick(&RHYTHMS)
        };
        for (n, &(st, len)) in rhythm.iter().enumerate() {
            let strong = st % 4 == 0;
            if n > 0 {
                cur += *rng.pick(&[-2, -1, -1, 0, 1, 1, 2, 3, -3]);
            }
            cur = cur.clamp(7, 16);
            if strong || (bar == 3 && n + 1 == rhythm.len()) {
                // encaixa em nota do acorde mais próxima
                let mut best = cur;
                for d in 0..=3 {
                    for c in [cur - d, cur + d] {
                        if tones.contains(&c.rem_euclid(7)) {
                            best = c;
                            break;
                        }
                    }
                    if best != cur || tones.contains(&cur.rem_euclid(7)) {
                        break;
                    }
                }
                cur = best.clamp(7, 16);
            }
            notes.push(Note { start: bar * 8 + st, len, idx: cur });
        }
    }
    if resolve {
        // termina na tônica
        if let Some(last) = notes.last_mut() {
            last.idx = if last.idx >= 11 { 14 } else { 7 };
            last.len = 8;
        }
    }
    notes
}

pub fn compose(rng: &mut Rng) -> Song {
    let root = 45 + rng.below(12) as i32; // A2..G#3
    let (_, scale) = *rng.pick(&MODES);
    let prog = *rng.pick(&PROGRESSIONS);
    let bpm = 72.0 + rng.below(49) as f64;
    let bass_pat = rng.pick(&[vec![0, 4], vec![0, 3, 4, 6], vec![0, 2, 4, 6], vec![0, 3, 6]]).clone();
    let arp_pat = *rng.pick(&[[0, 1, 2, 1, 0, 1, 2, 1], [0, 2, 1, 2, 0, 2, 1, 2], [0, 1, 2, 3, 2, 1, 2, 1]]);
    let mut kick = [false; 8];
    kick[0] = true;
    kick[4] = true;
    if rng.f() < 0.6 {
        kick[*rng.pick(&[3, 6, 7])] = true;
    }
    let phrase_a = gen_phrase(rng, &prog, false);
    let phrase_b = gen_phrase(rng, &prog, false);
    let lead = *rng.pick(&[Inst::Lead, Inst::Flute, Inst::Strings, Inst::Brass, Inst::Organ, Inst::Bell]);
    let pad = *rng.pick(&[Inst::Pad, Inst::Strings, Inst::Organ, Inst::Choir]);
    let arp = *rng.pick(&[Inst::Pluck, Inst::Piano, Inst::Marimba, Inst::Bell, Inst::Harp]);
    Song { root, scale, bpm, prog, bass_pat, arp_pat, kick, phrase_a, phrase_b, lead, pad, arp }
}

// ---------- síntese ----------

pub struct Mix {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

#[derive(Clone, Copy)]
pub enum Inst {
    Lead,
    Pad,
    Bass,
    Pluck,
    Flute,
    Strings,
    Brass,
    Organ,
    Bell,
    Choir,
    Piano,
    Marimba,
    Harp,
}

impl Inst {
    pub fn name(self) -> &'static str {
        match self {
            Inst::Lead => "synth lead",
            Inst::Pad => "pad",
            Inst::Bass => "baixo",
            Inst::Pluck => "pluck",
            Inst::Flute => "flauta",
            Inst::Strings => "cordas",
            Inst::Brass => "metais",
            Inst::Organ => "órgão",
            Inst::Bell => "sinos",
            Inst::Choir => "coral (vozes sintetizadas)",
            Inst::Piano => "piano",
            Inst::Marimba => "marimba",
            Inst::Harp => "harpa",
        }
    }
}

// ruído determinístico por amostra (não consome o RNG da música)
pub fn rng_noise(i: usize) -> f64 {
    let mut z = (i as u64).wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

pub fn voice(m: &mut Mix, start: f64, dur: f64, freq: f64, amp: f64, pan: f64, inst: Inst) {
    let (atk, rel, decay) = match inst {
        Inst::Lead => (0.025, 0.25, 0.9),
        Inst::Pad => (0.45, 0.7, 0.0),
        Inst::Bass => (0.012, 0.12, 1.6),
        Inst::Pluck => (0.004, 0.1, 5.0),
        Inst::Flute => (0.07, 0.2, 0.5),
        Inst::Strings => (0.18, 0.4, 0.2),
        Inst::Brass => (0.06, 0.15, 0.4),
        Inst::Organ => (0.01, 0.08, 0.0),
        Inst::Bell => (0.002, 0.3, 2.2),
        Inst::Choir => (0.5, 0.8, 0.0),
        Inst::Piano => (0.003, 0.15, 3.0),
        Inst::Marimba => (0.002, 0.08, 6.5),
        Inst::Harp => (0.002, 0.2, 3.8),
    };
    let total = dur + rel * 1.6;
    let s0 = (start * SR as f64) as usize;
    let n = (total * SR as f64) as usize;
    let (gl, gr) = ((1.0 - pan).sqrt(), (1.0 + pan).sqrt());
    let mut ph = 0.0;
    let mut ph2 = 0.0;
    for i in 0..n {
        let t = i as f64 / SR as f64;
        if s0 + i >= m.l.len() {
            break;
        }
        let mut env = if t < atk { t / atk } else { (-decay * (t - atk)).exp() };
        if matches!(inst, Inst::Lead) {
            env = env.max(0.0) * 0.55 + env.max(0.0) * 0.45 * (if t < dur { 1.0 } else { 0.0 });
        }
        if t > dur {
            env *= (-(t - dur) / rel * 4.0).exp();
        }
        let vib = if matches!(inst, Inst::Lead | Inst::Flute | Inst::Strings | Inst::Choir) { 1.0 + 0.0035 * (2.0 * PI * 5.2 * t).sin() * (t / 0.3).min(1.0) } else { 1.0 };
        ph += 2.0 * PI * freq * vib / SR as f64;
        let s = match inst {
            Inst::Lead => ph.sin() + 0.35 * (2.0 * ph).sin() + 0.12 * (3.0 * ph).sin(),
            Inst::Pad => {
                ph2 += 2.0 * PI * freq * 1.003 / SR as f64;
                0.5 * (ph.sin() + 0.2 * (2.0 * ph).sin() + ph2.sin() + 0.2 * (2.0 * ph2).sin())
            }
            Inst::Bass => ph.sin() + 0.4 * (2.0 * ph).sin() + 0.12 * (3.0 * ph).sin(),
            Inst::Flute => {
                let breath = (rng_noise(s0 + i) - 0.5) * 0.08 * (-t * 6.0).exp().max(0.3);
                ph.sin() + 0.12 * (2.0 * ph).sin() + 0.04 * (3.0 * ph).sin() + breath
            }
            Inst::Strings => {
                ph2 += 2.0 * PI * freq * 1.006 / SR as f64;
                let saw = |p: f64| (0..6).map(|k| ((k + 1) as f64 * p).sin() / (k + 1) as f64).sum::<f64>();
                0.35 * (saw(ph) + saw(ph2))
            }
            Inst::Brass => {
                let swell = 1.0 + 0.6 * (1.0 - (-t * 12.0).exp());
                ph.sin() * swell + 0.6 * (2.0 * ph).sin() + 0.45 * (3.0 * ph).sin() * swell + 0.25 * (4.0 * ph).sin() + 0.12 * (5.0 * ph).sin()
            }
            Inst::Organ => 0.6 * ph.sin() + 0.5 * (2.0 * ph).sin() + 0.35 * (3.0 * ph).sin() + 0.25 * (4.0 * ph).sin() + 0.15 * (6.0 * ph).sin(),
            Inst::Bell => {
                let m = (3.5 * ph).sin() * 1.5 * (-t * 4.0).exp();
                (ph + m).sin() + 0.4 * (2.76 * ph).sin() * (-t * 5.0).exp() + 0.2 * (5.4 * ph).sin() * (-t * 8.0).exp()
            }
            Inst::Choir => {
                ph2 += 2.0 * PI * freq * 0.997 / SR as f64;
                // formantes aproximados de "a": harmônicos fortes perto de 700 e 1200 Hz
                let form = |p: f64| (1..=8).map(|k| {
                    let f = freq * k as f64;
                    let g = (-((f - 750.0) / 300.0).powi(2)).exp() + 0.6 * (-((f - 1200.0) / 350.0).powi(2)).exp();
                    g * (k as f64 * p).sin() / (k as f64).sqrt()
                }).sum::<f64>();
                0.5 * (form(ph) + form(ph2)) + 0.25 * ph.sin()
            }
            Inst::Piano => {
                ph.sin() + 0.5 * (2.0 * ph).sin() * (-3.0 * t).exp() + 0.3 * (3.0 * ph).sin() * (-5.0 * t).exp() + 0.15 * (4.0 * ph).sin() * (-7.0 * t).exp() + 0.2 * (-t * 40.0).exp() * (5.0 * ph).sin()
            }
            Inst::Marimba => ph.sin() + 0.6 * (4.0 * ph).sin() * (-t * 25.0).exp() + 0.1 * (10.0 * ph).sin() * (-t * 60.0).exp(),
            Inst::Harp => ph.sin() + 0.35 * (2.0 * ph).sin() * (-t * 4.0).exp() + 0.2 * (3.0 * ph).sin() * (-t * 6.0).exp() + 0.1 * (5.0 * ph).sin() * (-t * 10.0).exp(),
            Inst::Pluck => ph.sin() + 0.5 * (2.0 * ph).sin() * (-8.0 * t).exp() + 0.25 * (3.0 * ph).sin() * (-12.0 * t).exp(),
        };
        let v = (s * env * amp) as f32;
        m.l[s0 + i] += v * gl as f32;
        m.r[s0 + i] += v * gr as f32;
    }
}

pub fn kick(m: &mut Mix, start: f64, amp: f64) {
    let s0 = (start * SR as f64) as usize;
    let n = (0.3 * SR as f64) as usize;
    let mut ph = 0.0;
    for i in 0..n {
        if s0 + i >= m.l.len() {
            break;
        }
        let t = i as f64 / SR as f64;
        let f = 48.0 + 90.0 * (-t * 30.0).exp();
        ph += 2.0 * PI * f / SR as f64;
        let v = (ph.sin() * (-t * 11.0).exp() * amp) as f32;
        m.l[s0 + i] += v;
        m.r[s0 + i] += v;
    }
}

pub fn noise_hit(m: &mut Mix, rng: &mut Rng, start: f64, len: f64, amp: f64, hp: f64, tone: f64, pan: f64) {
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
        prev = prev + (w - prev) * hp;
        let body = (2.0 * PI * 190.0 * t).sin() * tone;
        let v = ((hpv + body) * (-t / len * 6.0).exp() * amp) as f32;
        m.l[s0 + i] += v * gl as f32;
        m.r[s0 + i] += v * gr as f32;
    }
}

pub fn reverb(m: &mut Mix, wet: f32) {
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
    for (ch, off) in [(0usize, 0usize), (1, 23)] {
        let src = if ch == 0 { &m.l } else { &m.r };
        let mut acc = vec![0.0f32; src.len()];
        for d in [1557, 1617, 1491, 1422] {
            let c = comb(src, d + off, 0.78);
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

pub fn render(song: &Song, bars: usize, rng: &mut Rng) -> Mix {
    let eighth = 60.0 / song.bpm / 2.0;
    let bar_len = eighth * 8.0;
    let tail = 4.0;
    let total = ((bars as f64 * bar_len + tail) * SR as f64) as usize;
    let mut m = Mix { l: vec![0.0; total], r: vec![0.0; total] };
    let sections = bars.div_ceil(4);

    for bar in 0..bars {
        let sec = bar / 4;
        let in_sec = bar % 4;
        let t0 = bar as f64 * bar_len;
        let chord = song.prog[in_sec];
        let last_bar = bar == bars - 1;

        // pad: tríade sustentada
        for k in [0, 2, 4] {
            let f = hz(midi_of(song, chord + k + 7));
            let pan = (k as f64 - 2.0) * 0.12;
            voice(&mut m, t0, bar_len * 0.98, f, 0.075, pan, song.pad);
        }
        // baixo
        for (i, &p) in song.bass_pat.iter().enumerate() {
            let idx = if i % 2 == 1 && song.bass_pat.len() > 2 { chord + 4 - 7 } else { chord - 7 };
            let idx = if i == 2 && song.bass_pat.len() == 4 { chord } else { idx };
            let next = song.bass_pat.get(i + 1).copied().unwrap_or(8);
            voice(&mut m, t0 + p as f64 * eighth, (next - p) as f64 * eighth * 0.9, hz(midi_of(song, idx)), 0.26, 0.0, Inst::Bass);
        }
        // arpejo
        for (i, &a) in song.arp_pat.iter().enumerate() {
            let idx = chord + [0, 2, 4, 7][a] + 7;
            let pan = if i % 2 == 0 { -0.35 } else { 0.35 };
            voice(&mut m, t0 + i as f64 * eighth, eighth * 1.5, hz(midi_of(song, idx)), 0.07, pan, song.arp);
        }
        // bateria suave a partir da 2ª seção
        if sec >= 1 && sections > 2 && !(last_bar) {
            for i in 0..8 {
                let t = t0 + i as f64 * eighth;
                if song.kick[i] {
                    kick(&mut m, t, 0.5);
                }
                if i == 2 || i == 6 {
                    noise_hit(&mut m, rng, t, 0.16, 0.14, 0.35, 0.25, 0.0);
                }
                let vel = if i % 2 == 1 { 0.05 } else { 0.03 };
                noise_hit(&mut m, rng, t, 0.04, vel, 0.9, 0.0, if i % 2 == 0 { 0.3 } else { -0.3 });
            }
        }
        // melodia a partir da 2ª seção (a 1ª é introdução)
        if sec >= 1 || sections <= 2 {
            let phrase = if sec % 4 == 2 { &song.phrase_b } else { &song.phrase_a };
            let final_sec = sec == sections - 1;
            for n in phrase.iter().filter(|n| n.start / 8 == in_sec) {
                let mut idx = n.idx;
                let mut len = n.len;
                if final_sec && in_sec == 3 {
                    // fecha na tônica
                    if n.start % 8 == 0 || std::ptr::eq(n, phrase.last().unwrap()) {
                        idx = 14;
                        len = 8;
                    }
                }
                if sec % 4 == 3 {
                    idx += 0; // variação: mesma melodia, mas mais forte
                }
                let st = t0 + (n.start % 8) as f64 * eighth;
                voice(&mut m, st, len as f64 * eighth * 0.95, hz(midi_of(song, idx)), 0.2, 0.12, song.lead);
            }
        }
    }
    // acorde final de tônica
    let end = bars as f64 * bar_len;
    for k in [0, 2, 4] {
        voice(&mut m, end, 2.5, hz(midi_of(song, k + 7)), 0.07, 0.0, song.pad);
    }
    voice(&mut m, end, 2.5, hz(midi_of(song, -7)), 0.2, 0.0, Inst::Bass);
    m
}

pub fn finish(m: &mut Mix) {
    reverb(m, 1.0);
    let peak = m.l.iter().chain(m.r.iter()).fold(0.0f32, |a, &b| a.max(b.abs())).max(1e-6);
    let g = 0.89 / peak;
    let n = m.l.len();
    let fade = SR * 3;
    for i in 0..n {
        let f = if i + fade > n { (n - i) as f32 / fade as f32 } else { 1.0 };
        let fi = if i < SR / 4 { i as f32 / (SR / 4) as f32 } else { 1.0 };
        m.l[i] *= g * f * fi;
        m.r[i] *= g * f * fi;
    }
}


// ---------- API para WebAssembly (sem wasm-bindgen: funções C simples) ----------

pub fn mode_name(song: &Song) -> &'static str {
    MODES.iter().find(|(_, s)| *s == song.scale).map(|(n, _)| *n).unwrap_or("?")
}

/// Compõe, renderiza e devolve (música, descrição em JSON).
pub fn make(word: &str, bars: usize) -> (Mix, String) {
    let bars = bars.clamp(8, 128) / 4 * 4;
    let mut rng = Rng(seed_from_word(word));
    let song = compose(&mut rng);
    let mut m = render(&song, bars, &mut rng);
    finish(&mut m);
    let notes: Vec<String> = song
        .phrase_a
        .iter()
        .map(|n| format!("[{},{},{}]", n.start, n.len, midi_of(&song, n.idx) as i32))
        .collect();
    let json = format!(
        "{{\"seed\":\"{:016x}\",\"tom\":\"{}\",\"modo\":\"{}\",\"bpm\":{},\"compassos\":{},\"graus\":[{}],\"melodia\":\"{}\",\"acordes\":\"{}\",\"arpejo\":\"{}\",\"frase\":[{}]}}",
        seed_from_word(word),
        NOTE_NAMES[(song.root % 12) as usize],
        mode_name(&song),
        song.bpm as i32,
        bars,
        song.prog.iter().map(|d| (d + 1).to_string()).collect::<Vec<_>>().join(","),
        song.lead.name(),
        song.pad.name(),
        song.arp.name(),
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
    static STATE: Mutex<State> = Mutex::new(State { input: Vec::new(), pcm: Vec::new(), info: String::new() });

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
