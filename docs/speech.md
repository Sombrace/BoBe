# Speech

Speech is recognized and synthesized on the owner's hardware, and raw audio is
not stored. Models download from their publishers on first use and are not
part of BoBe's source or releases. On the Mac, macOS supplies the recognizer
and the voices for languages other than English.

| Surface | Recognition | Synthesis |
|---|---|---|
| Mac app | Apple Speech: `SpeechTranscriber` where macOS supports the language, otherwise `DictationTranscriber` (Greek) | The daemon's Phonon voice for English, streamed as Opus; the Mac's best system voice for other languages |
| Daemon (headless, physical body) | sherpa-onnx streaming Zipformer, English | Phonon, English |

macOS downloads, stores and updates the speech recognition model for each
language through `AssetInventory`, and BoBe reserves the one it listens with.
BoBe ends a turn when you pause for the chosen pause sensitivity (Tight
400 ms, Balanced 800 ms, Patient 1.5 s), then finalizes that utterance before
sending it. When the English model is still downloading, the daemon's English
recognizer hears you instead; other languages wait for the download. Languages
other than English are spoken with the best installed system voice: Premium,
then Enhanced, then the default. Owners can add better voices in System
Settings › Accessibility. The Phonon voice pack needs about 66 MB. The daemon
runs Phonon natively through `ptts` with no Python or model server, and
`BoBeService/src/voice/install_artifacts.rs` pins every model file's SHA-256.
Building the daemon needs a C++ compiler and libclang. Try a voice without a
provider with `bobe voice preview` ([command line](cli.md#working-with-bobe)).

## Models and licenses

Each license applies to its model, not to BoBe's code.

| Model | Used for | License | Source |
|---|---|---|---|
| Phonon 31M English, Q8 GGUF | Daemon voice | Apache-2.0, Gradium | [`gradium/phonon-31m-en`](https://huggingface.co/gradium/phonon-31m-en) at a pinned revision; builds on Kyutai's Pocket TTS |
| Voices Harper, Imogen, Hadley, Maeve, Edwin, Hugh | Daemon voice presets | Apache-2.0, Gradium | [`gradium/phonon-voices`](https://huggingface.co/gradium/phonon-voices) at a pinned revision |
| Streaming Zipformer English 20M | Daemon recognition | Apache-2.0 | [sherpa-onnx ASR models](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) |

The Phonon pack installs its `LICENSE` and a `NOTICE.txt` with its attribution
and Gradium's use terms; keep them when redistributing the weights or voices.
Only Apache-2.0 Phonon models qualify: the larger Phonon models are licensed for
noncommercial use only. Apple's speech recognition
models and system voices are part of macOS and are covered by its license;
BoBe neither ships nor redistributes them.
