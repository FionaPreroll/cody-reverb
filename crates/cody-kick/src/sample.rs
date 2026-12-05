//! The samples of the punch, from their files to the audio thread and back.
//!
//! The window picks a file, and its [`Loader`] reads and decodes it (`cody_kick_core::sample`) on
//! the thread of the file dialog (`cody_gui::browse`), notes its path in the parameters, which the
//! project saves, and puts the sample in a lock-free queue. The audio thread takes it from there
//! into the engine at the start of a block and puts the sample before into a second queue, which
//! the loader empties, and frees, before its next load: the audio thread neither allocates nor
//! frees nor locks. When the plugin starts, outside the audio thread, it loads the sample the
//! project names, e.g. after the host restored one.
//!
//! Not nice-plug's background thread: the file is read where the dialog runs anyway, and the
//! window keeps no `AsyncExecutor`. In nih-plug, an executor that the window kept held the wrapper
//! of the plugin, which holds the window, so neither was ever freed, and a host on Windows crashed
//! when it then unloaded the library; the suite's fork of nice-plug holds the wrapper weakly.

use std::io::Read as _;
use std::path::Path;
use std::sync::{Arc, RwLock};

use cody_glue::{read, write};
use cody_kick_core::engine::Engine;
use cody_kick_core::i18n::SampleError;
use cody_kick_core::sample::{MAX_BYTES, Sample};
use crossbeam_queue::ArrayQueue;

use crate::CodyKickParams;

/// How many samples wait in each queue at most.
const QUEUE: usize = 4;

/// What the window shows of the punch's sample.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    /// The name of the file of the sample, empty for none.
    pub name: String,
    /// Why the last sample couldn't be loaded, until one is.
    pub error: Option<SampleError>,
}

/// A sample with the path of its file; none for an empty path.
struct Loaded {
    path: String,
    sample: Option<Sample>,
}

/// The way of the samples between the loader, the plugin and the audio thread.
pub struct Handover {
    /// Loaded, on their way to the audio thread.
    incoming: Arc<ArrayQueue<Loaded>>,
    /// Put out by the audio thread, on their way to the loader, which frees them.
    outgoing: Arc<ArrayQueue<Loaded>>,
    /// One the outgoing queue had no room for, until it has.
    pending: Option<Loaded>,
    /// The path of the sample the engine holds.
    current: String,
    /// What the window shows.
    status: Arc<RwLock<Status>>,
}

impl Default for Handover {
    fn default() -> Self {
        Self {
            incoming: Arc::new(ArrayQueue::new(QUEUE)),
            outgoing: Arc::new(ArrayQueue::new(QUEUE)),
            pending: None,
            current: String::new(),
            status: Arc::default(),
        }
    }
}

/// Reads and decodes a sample's file, at most [`MAX_BYTES`] of it.
fn load(path: &Path) -> Result<Sample, SampleError> {
    let file = std::fs::File::open(path).map_err(|_| SampleError::ReadFailed)?;
    let mut bytes = Vec::new();
    let limit = u64::try_from(MAX_BYTES)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    file.take(limit)
        .read_to_end(&mut bytes)
        .map_err(|_| SampleError::ReadFailed)?;
    Sample::decode(&bytes)
}

/// The name of a file, by its path.
fn name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned())
}

/// Loads the punch's samples for the window, outside the audio thread, and hands them to it.
#[derive(Clone)]
pub struct Loader {
    params: Arc<CodyKickParams>,
    incoming: Arc<ArrayQueue<Loaded>>,
    outgoing: Arc<ArrayQueue<Loaded>>,
    status: Arc<RwLock<Status>>,
}

impl Loader {
    /// What the window shows.
    #[must_use]
    pub fn status(&self) -> Status {
        read(&self.status).clone()
    }

    /// Loads the sample in a file and puts it in the queue to the audio thread, after freeing
    /// those the audio thread put out; the project notes its path. A file that can't be loaded
    /// keeps the sample before and says why.
    pub fn load(&self, path: &Path) {
        while self.outgoing.pop().is_some() {}
        match load(path) {
            Ok(sample) => {
                let path = path.to_string_lossy().into_owned();
                path.clone_into(&mut write(&self.params.sample));
                *write(&self.status) = Status {
                    name: name(&path),
                    error: None,
                };
                // While the plugin doesn't run, the oldest waiting one gives way.
                drop(self.incoming.force_push(Loaded {
                    path,
                    sample: Some(sample),
                }));
            }
            Err(error) => write(&self.status).error = Some(error),
        }
    }
}

impl Handover {
    /// The loader of the window, which notes the samples it loads in the parameters.
    #[must_use]
    pub fn loader(&self, params: Arc<CodyKickParams>) -> Loader {
        Loader {
            params,
            incoming: self.incoming.clone(),
            outgoing: self.outgoing.clone(),
            status: self.status.clone(),
        }
    }

    /// Puts a sample into the engine and gives back the one before, with their paths.
    fn swap(&mut self, engine: &mut Engine, loaded: Loaded) -> Loaded {
        Loaded {
            sample: engine.swap_sample(loaded.sample),
            path: core::mem::replace(&mut self.current, loaded.path),
        }
    }

    /// On the audio thread, at the start of a block: puts the samples loaded into the engine and
    /// the ones before into the queue to the loader, without allocating, freeing or locking.
    pub fn take(&mut self, engine: &mut Engine) {
        if let Some(spent) = self.pending.take()
            && let Err(spent) = self.outgoing.push(spent)
        {
            self.pending = Some(spent);
            return;
        }
        while let Some(loaded) = self.incoming.pop() {
            let spent = self.swap(engine, loaded);
            if let Err(spent) = self.outgoing.push(spent) {
                self.pending = Some(spent);
                return;
            }
        }
    }

    /// Outside the audio thread, when the plugin starts: puts in what was loaded meanwhile, frees
    /// what was put out, and loads the sample the project names if the engine holds another, e.g.
    /// after the host restored a project. A file that can't be loaded leaves the punch without a
    /// sample, and its path in the project, for when it is back.
    pub fn settle(&mut self, engine: &mut Engine, params: &CodyKickParams) {
        while let Some(loaded) = self.incoming.pop() {
            drop(self.swap(engine, loaded));
        }
        while self.outgoing.pop().is_some() {}
        self.pending = None;
        let path = read(&params.sample).clone();
        if path == self.current {
            return;
        }
        let (sample, error) = if path.is_empty() {
            (None, None)
        } else {
            match load(Path::new(&path)) {
                Ok(sample) => (Some(sample), None),
                Err(error) => (None, Some(error)),
            }
        };
        *write(&self.status) = Status {
            name: name(&path),
            error,
        };
        drop(self.swap(engine, Loaded { path, sample }));
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use cody_glue::{read, write};
    use cody_kick_core::engine::Engine;
    use cody_kick_core::i18n::{Lang, SampleError};

    use super::Handover;
    use crate::CodyKickParams;

    /// A WAV file of one channel at 48 kHz, 16 bits, with some frames at half the level.
    fn wav(name: &str, frames: usize) -> PathBuf {
        let mut bytes = Vec::new();
        let data = u32::try_from(frames * 2).unwrap();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        for value in [1_u16, 1] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for value in [48_000_u32, 96_000] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for value in [2_u16, 16] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data.to_le_bytes());
        for _ in 0..frames {
            bytes.extend_from_slice(&16_384_i16.to_le_bytes());
        }
        let folder = std::env::temp_dir().join(format!("cody-kick-sample-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn samples_go_to_the_engine_and_back() {
        let params = Arc::new(CodyKickParams::new(Lang::En));
        let mut handover = Handover::default();
        let mut engine = Engine::new(48_000.0);
        let loader = handover.loader(params.clone());
        let first = wav("first.wav", 10);
        loader.load(&first);
        // The project names it, the window shows it, the engine gets it at the next block.
        assert_eq!(*read(&params.sample), first.to_string_lossy());
        assert_eq!(loader.status().name, "first.wav");
        assert_eq!(engine.sample(), None);
        handover.take(&mut engine);
        assert_eq!(
            engine.sample().map(|sample| sample.frames().len()),
            Some(10)
        );
        // The next one puts the first out, which the background frees with its next load.
        loader.load(&wav("second.wav", 20));
        handover.take(&mut engine);
        assert_eq!(
            engine.sample().map(|sample| sample.frames().len()),
            Some(20)
        );
        assert_eq!(handover.outgoing.len(), 1);
        // A file that can't be loaded keeps the sample and says why.
        loader.load(&first.with_file_name("missing.wav"));
        assert!(handover.outgoing.is_empty());
        handover.take(&mut engine);
        assert_eq!(
            engine.sample().map(|sample| sample.frames().len()),
            Some(20)
        );
        let status = loader.status();
        assert_eq!(status.name, "second.wav");
        assert_eq!(status.error, Some(SampleError::ReadFailed));
    }

    #[test]
    fn a_full_queue_holds_the_sample_put_out_until_it_has_room() {
        let params = Arc::new(CodyKickParams::new(Lang::En));
        let mut handover = Handover::default();
        let mut engine = Engine::new(48_000.0);
        handover.loader(params).load(&wav("one.wav", 4));
        // Nobody frees what the audio thread put out: the queue is full.
        for _ in 0..super::QUEUE {
            let spent = super::Loaded {
                path: String::new(),
                sample: None,
            };
            assert!(handover.outgoing.push(spent).is_ok());
        }
        let length = |engine: &Engine| engine.sample().map(|sample| sample.frames().len());
        // The sample goes in; the one before waits.
        handover.take(&mut engine);
        assert_eq!(length(&engine), Some(4));
        assert!(handover.pending.is_some());
        // While it waits, no other sample goes in.
        handover.incoming.force_push(super::Loaded {
            path: wav("two.wav", 6).to_string_lossy().into_owned(),
            sample: Some(
                cody_kick_core::sample::Sample::decode(&std::fs::read(wav("two.wav", 6)).unwrap())
                    .unwrap(),
            ),
        });
        handover.take(&mut engine);
        assert_eq!(length(&engine), Some(4));
        // Once there is room, both move on.
        while handover.outgoing.pop().is_some() {}
        handover.take(&mut engine);
        assert_eq!(length(&engine), Some(6));
        assert!(handover.pending.is_none());
        assert_eq!(handover.outgoing.len(), 2);
    }

    #[test]
    fn the_project_names_the_sample_it_loads_when_it_starts() {
        let params = Arc::new(CodyKickParams::new(Lang::De));
        let mut handover = Handover::default();
        let loader = handover.loader(params.clone());
        let mut engine = Engine::new(48_000.0);
        // No sample: nothing to do.
        handover.settle(&mut engine, &params);
        assert_eq!(engine.sample(), None);
        let path = wav("saved.wav", 8).to_string_lossy().into_owned();
        path.clone_into(&mut write(&params.sample));
        handover.settle(&mut engine, &params);
        assert_eq!(engine.sample().map(|sample| sample.frames().len()), Some(8));
        assert_eq!(loader.status().name, "saved.wav");
        // A file that is gone leaves the punch without a sample but the project with its path.
        let gone = path.replace("saved.wav", "gone.wav");
        gone.clone_into(&mut write(&params.sample));
        handover.settle(&mut engine, &params);
        assert_eq!(engine.sample(), None);
        assert_eq!(*read(&params.sample), gone);
        let status = loader.status();
        assert_eq!(
            (status.name.as_str(), status.error),
            ("gone.wav", Some(SampleError::ReadFailed))
        );
    }
}
