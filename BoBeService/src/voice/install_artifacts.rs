use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub(crate) enum VoiceModelKind {
    Tts,
    Stt,
}

impl VoiceModelKind {
    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Tts => crate::constants::voice_wire::MODEL_KIND_TTS,
            Self::Stt => crate::constants::voice_wire::MODEL_KIND_STT,
        }
    }

    pub(super) fn all() -> impl Iterator<Item = VoiceModelKind> {
        ARTIFACTS.iter().map(|a| a.kind)
    }
}

pub(super) struct ModelFile {
    pub(super) path: &'static str,
    pub(super) url: &'static str,
    pub(super) sha256: &'static str,
    pub(super) max_bytes: u64,
}

pub(super) struct ModelArtifact {
    pub(super) kind: VoiceModelKind,
    pub(super) files: &'static [ModelFile],
    pub(super) is_tarball: bool,
    pub(super) target_subpath: &'static str,
    pub(super) required_files: &'static [&'static str],
}

const PHONON_FILES: &[ModelFile] = &[
    ModelFile {
        path: "config.json",
        url: "https://huggingface.co/gradium/phonon-31m-en/resolve/0a1604157a6c659480e779361a61f809451d0d49/config.json",
        sha256: "b5d0f88353638370d94035b7d73d7d6577c0554d78f8d7ecfd40490aae39ae85",
        max_bytes: 4_634,
    },
    ModelFile {
        path: "tokenizer.json",
        url: "https://huggingface.co/gradium/phonon-31m-en/resolve/0a1604157a6c659480e779361a61f809451d0d49/tokenizer.json",
        sha256: "691a00068fa7b989f2f3e5ae5daa2d1a5bb319f2d5360deafcfb19a8bb6e7936",
        max_bytes: 277_967,
    },
    ModelFile {
        path: "model.q8.gguf",
        url: "https://huggingface.co/gradium/phonon-31m-en/resolve/0a1604157a6c659480e779361a61f809451d0d49/model.q8.gguf",
        sha256: "a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae",
        max_bytes: 64_512_352,
    },
    ModelFile {
        path: "LICENSE",
        url: "https://huggingface.co/gradium/phonon-31m-en/resolve/0a1604157a6c659480e779361a61f809451d0d49/LICENSE",
        sha256: "c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4",
        max_bytes: 11_357,
    },
    ModelFile {
        path: "embeddings/alba.safetensors",
        url: "https://huggingface.co/gradium/phonon-voices/resolve/0ee17205f254b5abc43b266c8a0f215565c352f7/voices/4SZHfMpw-p46Ywgs.safetensors",
        sha256: "6b3da6e2d796a20c51af892c482bd6509fb88267a221aff83c870843dee2a123",
        max_bytes: 256_136,
    },
    ModelFile {
        path: "embeddings/azelma.safetensors",
        url: "https://huggingface.co/gradium/phonon-voices/resolve/0ee17205f254b5abc43b266c8a0f215565c352f7/voices/gDT1nz7Ie36ZhL-C.safetensors",
        sha256: "1980ab3c35fa98a25b5f3b5e643fd852e14ca8a12a4a26b06aaf1abf2a8c68b1",
        max_bytes: 256_136,
    },
    ModelFile {
        path: "embeddings/eponine.safetensors",
        url: "https://huggingface.co/gradium/phonon-voices/resolve/0ee17205f254b5abc43b266c8a0f215565c352f7/voices/bXwrkHhURL1VFJdG.safetensors",
        sha256: "a879938aa9a2df0a8220bdadef88137929f71e887bd91e7db205bd5fa11661d2",
        max_bytes: 256_136,
    },
    ModelFile {
        path: "embeddings/fantine.safetensors",
        url: "https://huggingface.co/gradium/phonon-voices/resolve/0ee17205f254b5abc43b266c8a0f215565c352f7/voices/6PWnV0Nq4wu7RVBT.safetensors",
        sha256: "56494ee67d533ad227ff0dfd0b1c13ff5aa91f1ad6e596e66c2986ba3005e844",
        max_bytes: 256_136,
    },
    ModelFile {
        path: "embeddings/javert.safetensors",
        url: "https://huggingface.co/gradium/phonon-voices/resolve/0ee17205f254b5abc43b266c8a0f215565c352f7/voices/zUCxzrOrugTSis03.safetensors",
        sha256: "ff1d0735b8b45710462b1d1f846da040f970c6eb62c7c2f36dbfb8e5bde74f1e",
        max_bytes: 256_136,
    },
    ModelFile {
        path: "embeddings/marius.safetensors",
        url: "https://huggingface.co/gradium/phonon-voices/resolve/0ee17205f254b5abc43b266c8a0f215565c352f7/voices/YyKcxPG7iIgS3jsK.safetensors",
        sha256: "3169d74b47a54d1eb15e4c243f56393abe9fe90c7e1c308ecf96ee67618b152a",
        max_bytes: 256_136,
    },
];

pub(super) const ARTIFACTS: &[ModelArtifact] = &[
    ModelArtifact {
        kind: VoiceModelKind::Tts,
        files: PHONON_FILES,
        is_tarball: false,
        target_subpath: crate::constants::voice_wire::POCKET_TTS_MODEL_DIR,
        required_files: &[
            "config.json",
            "tokenizer.json",
            "model.q8.gguf",
            "LICENSE",
            "embeddings/alba.safetensors",
            "embeddings/azelma.safetensors",
            "embeddings/eponine.safetensors",
            "embeddings/fantine.safetensors",
            "embeddings/javert.safetensors",
            "embeddings/marius.safetensors",
            "NOTICE.txt",
        ],
    },
    ModelArtifact {
        kind: VoiceModelKind::Stt,
        files: &[ModelFile {
            path: "stt.tar.bz2",
            url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-streaming-zipformer-en-20M-2023-02-17.tar.bz2",
            sha256: "9c559283e8498d3fe95913c79ca1cb454bb26281ac2b102b41306c7d752765d9",
            max_bytes: 140_000_000,
        }],
        is_tarball: true,
        target_subpath: crate::constants::voice_wire::STREAMING_STT_MODEL_DIR,
        required_files: &[
            "encoder-epoch-99-avg-1.int8.onnx",
            "decoder-epoch-99-avg-1.onnx",
            "joiner-epoch-99-avg-1.int8.onnx",
            "tokens.txt",
            "test_wavs/0.wav",
        ],
    },
];

#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct VoiceInstallSnapshot {
    pub(crate) models: Vec<ModelProgress>,
    pub(crate) status: InstallStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) struct ModelProgress {
    pub(crate) kind: VoiceModelKind,
    pub(crate) label: &'static str,
    pub(crate) status: String,
    pub(crate) bytes_downloaded: u64,
    pub(crate) bytes_total: Option<u64>,
    pub(crate) percent: Option<u8>,
}

impl ModelProgress {
    pub(super) fn pending(kind: VoiceModelKind) -> Self {
        Self {
            kind,
            label: kind.label(),
            status: "pending".into(),
            bytes_downloaded: 0,
            bytes_total: None,
            percent: None,
        }
    }

    pub(super) fn complete(kind: VoiceModelKind, note: &str) -> Self {
        Self {
            kind,
            label: kind.label(),
            status: note.into(),
            bytes_downloaded: 0,
            bytes_total: None,
            percent: Some(100),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum InstallStatus {
    #[default]
    Idle,
    Running,
    Complete,
    Canceled,
    Failed,
}
