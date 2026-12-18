use mp3lame_encoder::{max_required_buffer_size, Bitrate, Builder, FlushNoGap, InterleavedPcm, Quality};
use palavra_musica::*;
use std::io::{self, Write};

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
    println!("timbres: melodia={} | acordes={} | arpejo={}", song.lead.name(), song.pad.name(), song.arp.name());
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
