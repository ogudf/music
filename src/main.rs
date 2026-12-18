use mp3lame_encoder::{max_required_buffer_size, Bitrate, Builder, FlushNoGap, InterleavedPcm, Quality};
use std::f64::consts::PI;
use std::io::{self, Write};

const SR: usize = 44100;

// ---------- seed + RNG ----------

fn seed_from_word(word: &str) -> u64 {
    // FNV-1a 64 bits: estável entre execuções e máquinas.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in word.trim().to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

struct Rng(u64);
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

const MODES: [(&str, [i32; 7]); 5] = [
    ("maior (jônio)", [0, 2, 4, 5, 7, 9, 11]),
    ("menor natural", [0, 2, 3, 5, 7, 8, 10]),
    ("dórico", [0, 2, 3, 5, 7, 9, 10]),
    ("mixolídio", [0, 2, 4, 5, 7, 9, 10]),
    ("lídio", [0, 2, 4, 6, 7, 9, 11]),
];
const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

// progressões (graus da escala, base 0) de 4 compassos — todas clássicas
const PROGRESSIONS: [[i32; 4]; 8] = [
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
const RHYTHMS: [&[(usize, usize)]; 8] = [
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
struct Note {
    start: usize, // em colcheias desde o início da frase
    len: usize,
    idx: i32, // índice na escala (7 = uma oitava acima)
}

struct Song {
    root: i32,
    scale: [i32; 7],
    bpm: f64,
    prog: [i32; 4],
    bass_pat: Vec<usize>,
    arp_pat: [usize; 8],
    kick: [bool; 8],
    phrase_a: Vec<Note>,
    phrase_b: Vec<Note>,
}

fn midi_of(s: &Song, idx: i32) -> f64 {
    let oct = idx.div_euclid(7);
    let step = idx.rem_euclid(7) as usize;
    (s.root + 12 * oct + s.scale[step]) as f64
}
fn hz(m: f64) -> f64 {
    440.0 * 2f64.powf((m - 69.0) / 12.0)
}

fn gen_phrase(rng: &mut Rng, prog: &[i32; 4], resolve: bool) -> Vec<Note> {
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

fn compose(rng: &mut Rng) -> Song {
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
    Song { root, scale, bpm, prog, bass_pat, arp_pat, kick, phrase_a, phrase_b }
}

// ---------- síntese ----------

struct Mix {
    l: Vec<f32>,
    r: Vec<f32>,
}

#[derive(Clone, Copy)]
enum Inst {
    Lead,
    Pad,
    Bass,
    Pluck,
}

fn voice(m: &mut Mix, start: f64, dur: f64, freq: f64, amp: f64, pan: f64, inst: Inst) {
    let (atk, rel, decay) = match inst {
        Inst::Lead => (0.025, 0.25, 0.9),
        Inst::Pad => (0.45, 0.7, 0.0),
        Inst::Bass => (0.012, 0.12, 1.6),
        Inst::Pluck => (0.004, 0.1, 5.0),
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
        let vib = if matches!(inst, Inst::Lead) { 1.0 + 0.0035 * (2.0 * PI * 5.2 * t).sin() * (t / 0.3).min(1.0) } else { 1.0 };
        ph += 2.0 * PI * freq * vib / SR as f64;
        let s = match inst {
            Inst::Lead => ph.sin() + 0.35 * (2.0 * ph).sin() + 0.12 * (3.0 * ph).sin(),
            Inst::Pad => {
                ph2 += 2.0 * PI * freq * 1.003 / SR as f64;
                0.5 * (ph.sin() + 0.2 * (2.0 * ph).sin() + ph2.sin() + 0.2 * (2.0 * ph2).sin())
            }
            Inst::Bass => ph.sin() + 0.4 * (2.0 * ph).sin() + 0.12 * (3.0 * ph).sin(),
            Inst::Pluck => ph.sin() + 0.5 * (2.0 * ph).sin() * (-8.0 * t).exp() + 0.25 * (3.0 * ph).sin() * (-12.0 * t).exp(),
        };
        let v = (s * env * amp) as f32;
        m.l[s0 + i] += v * gl as f32;
        m.r[s0 + i] += v * gr as f32;
    }
}

fn kick(m: &mut Mix, start: f64, amp: f64) {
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

fn noise_hit(m: &mut Mix, rng: &mut Rng, start: f64, len: f64, amp: f64, hp: f64, tone: f64, pan: f64) {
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

fn reverb(m: &mut Mix, wet: f32) {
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

fn render(song: &Song, bars: usize, rng: &mut Rng) -> Mix {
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
            voice(&mut m, t0, bar_len * 0.98, f, 0.075, pan, Inst::Pad);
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
            voice(&mut m, t0 + i as f64 * eighth, eighth * 1.5, hz(midi_of(song, idx)), 0.07, pan, Inst::Pluck);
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
                voice(&mut m, st, len as f64 * eighth * 0.95, hz(midi_of(song, idx)), 0.2, 0.12, Inst::Lead);
            }
        }
    }
    // acorde final de tônica
    let end = bars as f64 * bar_len;
    for k in [0, 2, 4] {
        voice(&mut m, end, 2.5, hz(midi_of(song, k + 7)), 0.07, 0.0, Inst::Pad);
    }
    voice(&mut m, end, 2.5, hz(midi_of(song, -7)), 0.2, 0.0, Inst::Bass);
    m
}

fn finish(m: &mut Mix) {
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

fn encode_mp3(m: &Mix, path: &str) -> Result<(), String> {
    let mut b = Builder::new().ok_or("falha ao iniciar LAME")?;
    b.set_num_channels(2).map_err(|e| format!("{e:?}"))?;
    b.set_sample_rate(SR as u32).map_err(|e| format!("{e:?}"))?;
    b.set_brate(Bitrate::Kbps192).map_err(|e| format!("{e:?}"))?;
    b.set_quality(Quality::Best).map_err(|e| format!("{e:?}"))?;
    let mut enc = b.build().map_err(|e| format!("{e:?}"))?;
    let mut pcm = Vec::with_capacity(m.l.len() * 2);
    for i in 0..m.l.len() {
        pcm.push((m.l[i].clamp(-1.0, 1.0) * 32767.0) as i16);
        pcm.push((m.r[i].clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    let mut out: Vec<u8> = Vec::new();
    out.reserve(max_required_buffer_size(pcm.len()));
    let n = enc.encode(InterleavedPcm(&pcm), out.spare_capacity_mut()).map_err(|e| format!("{e:?}"))?;
    unsafe { out.set_len(out.len() + n) };
    out.reserve(8192);
    let n = enc.flush::<FlushNoGap>(out.spare_capacity_mut()).map_err(|e| format!("{e:?}"))?;
    unsafe { out.set_len(out.len() + n) };
    std::fs::write(path, out).map_err(|e| e.to_string())
}

fn main() {
    let mut word: Option<String> = None;
    let mut output: Option<String> = None;
    let mut bars = 32usize;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-o" | "--output" => output = args.next(),
            "-b" | "--bars" => bars = args.next().and_then(|v| v.parse().ok()).unwrap_or(32),
            "-h" | "--help" => {
                println!("uso: palavra-musica [PALAVRA] [-o arquivo.mp3] [-b compassos (padrão 32)]");
                return;
            }
            _ => word = Some(a),
        }
    }
    let word = word.unwrap_or_else(|| {
        print!("Digite uma palavra: ");
        io::stdout().flush().ok();
        let mut s = String::new();
        io::stdin().read_line(&mut s).ok();
        s.trim().to_string()
    });
    if word.is_empty() {
        eprintln!("nenhuma palavra informada");
        std::process::exit(1);
    }
    let bars = bars.clamp(8, 128) / 4 * 4;
    let seed = seed_from_word(&word);
    let mut rng = Rng(seed);
    let song = compose(&mut rng);
    let mode_name = MODES.iter().find(|(_, s)| *s == song.scale).map(|(n, _)| *n).unwrap_or("?");
    let path = output.unwrap_or_else(|| {
        let safe: String = word.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
        std::fs::create_dir_all("out").ok();
        format!("out/{safe}.mp3")
    });
    println!("palavra: {word}");
    println!("seed:    {seed} (0x{seed:016x})");
    println!("tom:     {} {} | {:.0} bpm | {} compassos", NOTE_NAMES[(song.root % 12) as usize], mode_name, song.bpm, bars);
    println!("graus:   {:?}", song.prog.iter().map(|d| d + 1).collect::<Vec<_>>());
    let mut m = render(&song, bars, &mut rng);
    finish(&mut m);
    match encode_mp3(&m, &path) {
        Ok(()) => println!("gerado:  {path} ({:.0}s, instrumental)", m.l.len() as f64 / SR as f64),
        Err(e) => {
            eprintln!("erro ao gerar mp3: {e}");
            std::process::exit(1);
        }
    }
}
