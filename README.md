# music

CLI em Rust que transforma uma palavra em uma seed e a seed em uma música instrumental em MP3.

A mesma palavra sempre gera a mesma música. Não há voz nem letra: só melodia, acordes, baixo, arpejo e bateria suave, tudo sintetizado no código.

## Build

Precisa de Rust e de um compilador C (o encoder LAME é compilado junto).

```bash
make        # compila e deixa o executável em ./bin
```

## Uso

```bash
./bin oceano                  # gera out/oceano.mp3
./bin                         # pergunta a palavra
./bin sol -o sol.mp3 -b 16    # arquivo e número de compassos (padrão 32)
```

O terminal mostra a seed, a escala, o compasso, a harmonia e os timbres sorteados.

## Como funciona

- A palavra (sem diferenciar maiúsculas) passa por FNV-1a de 64 bits e vira a seed.
- Nada é escolhido de listas prontas: a seed alimenta um gerador (SplitMix64) que sorteia **tudo**:
  - **escala**: reparte 12 semitons em 5 a 8 passos de 1 a 3 semitons (exige terça e quinta);
  - **compasso**: 6 a 16 passos, com grupos de acento (3+3, 4+4, 3+4+2, ...), andamento de 52 a 152 bpm e swing;
  - **harmonia**: passeio pelos graus com "personalidade" própria, 2 a 8 acordes, tríades ou com sétima;
  - **timbres**: espectro de harmônicos, FM, desafinação, inarmonicidade, sopro, envelope e vibrato de cada voz;
  - **bateria, baixo, acordes rítmicos e arpejo**: padrões gerados sobre o compasso (ou ausentes);
  - **melodia**: motivos de ritmo e contorno que se repetem pelos acordes, frases A/B/C e cadência na tônica;
  - **forma**: intro, seções, quebras, oitava acima no refrão, modulação e final;
  - **mixagem**: reverb (tamanho e quantidade), eco, filtro e chiado de vinil.
- Síntese própria, reverb e fade-out; codificação MP3 com LAME a 192 kbps.

## Site (WebAssembly)

```bash
make serve    # compila o .wasm e serve web/ em http://localhost:8000
```

Digite a palavra e a música é gerada no próprio navegador (o núcleo em `src/lib.rs` compilado para `wasm32-unknown-unknown`, sem JS de síntese). A página toca o áudio, mostra a forma de onda, a ficha da música (tom, andamento, timbres, seed), a frase da melodia e baixa em WAV. O MP3 continua só na CLI.
