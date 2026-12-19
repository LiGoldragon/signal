//! The signal file: a value of one type, kept in a file, and read back only
//! as that type.
//!
//! A signal file begins with the digest of the type it holds, as a
//! connection begins with its greeting, and then the value as one Signal
//! frame. The digest is the type's own [`Contracted::CONTRACT_DIGEST`], in
//! eight little-endian bytes; the frame is what [`FrameWriting::write_frame`]
//! writes, and it is read with the bounds [`FrameReading::read_frame`] reads
//! under: [`crate::frame::MAXIMUM_SIGNAL_BYTES`] and [`crate::portable::MAXIMUM_SIGNAL_DEPTH`] unless a
//! caller states others.
//!
//! A file whose digest is not the type's own is refused, as a peer whose
//! greeting does not match is. There is no upgrade and no reading as one type
//! and then another to see which fits: a file of another digest is read by
//! the build that wrote it, or not at all. A refusal is the caller's to
//! report; the code that finds it goes on. The frame must end at EOF.
//!
//! [`SignalFileWriting`] and [`SignalFileReading`] are borne by any blocking
//! byte sink and source, as [`FrameWriting`] and [`FrameReading`] are.
//! [`SignalFile`] is the file at one path: it writes whole to a sibling
//! ending `.next` and renames it into place, so a reader sees the old file or
//! the new, never half of one.

use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io::{self, ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

use rkyv::rancor::Error;
use thiserror::Error;

use crate::{
    accord::Contracted,
    frame::{FrameCapacity, FrameError, FrameReading, FrameWriting},
    generated::signal::ContractDigest,
    portable::{Restorable, Signal, SignalDepth, Signalizable},
};

/// The width of the digest that opens every signal file.
pub const SIGNAL_FILE_DIGEST_BYTES: usize = 8;

/// The ending of the sibling a signal file is written to before it is
/// renamed into place.
pub const SIGNAL_FILE_NEXT_ENDING: &str = ".next";

/// Why a signal file was not read or not written.
#[derive(Debug, Error)]
pub enum SignalFileRefusal {
    /// The file begins with the digest of another type.
    #[error("signal file holds another type: its digest is {}", .found.0)]
    Foreign { found: ContractDigest },
    /// The file is absent or could not be read.
    #[error("signal file could not be read: {0}")]
    Unreadable(ErrorKind),
    /// The file could not be written, or put in place.
    #[error("signal file could not be written: {0}")]
    Unwritable(ErrorKind),
    /// The frame after the digest could not be read or written.
    #[error("signal file frame refused: {0}")]
    Unframed(#[from] FrameError),
    /// The frame is followed by at least one byte.
    #[error("signal file has trailing bytes after its frame")]
    TrailingBytes,
    /// The frame was read and does not restore as the type.
    #[error("signal file value could not be restored: {0}")]
    Unrestorable(Error),
    /// The value could not be archived.
    #[error("signal value could not be archived: {0}")]
    Unarchivable(Error),
}

/// A blocking byte sink accepts one signal file: the digest of the type, then
/// the value as a frame.
pub trait SignalFileWriting {
    fn write_signal_file<T>(&mut self, value: &T) -> Result<(), SignalFileRefusal>
    where
        T: Contracted + Signalizable,
    {
        self.write_signal_file_within(value, FrameCapacity::default())
    }

    /// Write under a stated capacity, for a value larger than the default.
    fn write_signal_file_within<T>(
        &mut self,
        value: &T,
        capacity: FrameCapacity,
    ) -> Result<(), SignalFileRefusal>
    where
        T: Contracted + Signalizable;
}

impl<W: Write> SignalFileWriting for W {
    fn write_signal_file_within<T>(
        &mut self,
        value: &T,
        capacity: FrameCapacity,
    ) -> Result<(), SignalFileRefusal>
    where
        T: Contracted + Signalizable,
    {
        let signal = value.signalize().map_err(SignalFileRefusal::Unarchivable)?;
        self.write_all(&T::CONTRACT_DIGEST.0.to_le_bytes())
            .map_err(|error| SignalFileRefusal::Unwritable(error.kind()))?;
        self.write_frame(&signal, capacity)?;
        Ok(())
    }
}

/// A blocking byte source yields one signal file: it reads the digest, refuses
/// any but the type's own, then reads the value and requires EOF.
pub trait SignalFileReading {
    fn read_signal_file<T>(&mut self) -> Result<T, SignalFileRefusal>
    where
        T: Contracted,
        Signal<T>: Restorable<T>,
    {
        self.read_signal_file_within(FrameCapacity::default(), SignalDepth::default())
    }

    /// Read under a stated capacity and depth, for a type that nests deeper or
    /// is larger than the shared defaults.
    fn read_signal_file_within<T>(
        &mut self,
        capacity: FrameCapacity,
        depth: SignalDepth,
    ) -> Result<T, SignalFileRefusal>
    where
        T: Contracted,
        Signal<T>: Restorable<T>;
}

impl<R: Read> SignalFileReading for R {
    fn read_signal_file_within<T>(
        &mut self,
        capacity: FrameCapacity,
        depth: SignalDepth,
    ) -> Result<T, SignalFileRefusal>
    where
        T: Contracted,
        Signal<T>: Restorable<T>,
    {
        let mut digest = [0_u8; SIGNAL_FILE_DIGEST_BYTES];
        self.read_exact(&mut digest)
            .map_err(|error| SignalFileRefusal::Unreadable(error.kind()))?;
        let found = ContractDigest(i64::from_le_bytes(digest));
        if found != T::CONTRACT_DIGEST {
            return Err(SignalFileRefusal::Foreign { found });
        }
        let body = self.read_frame(capacity)?;
        let mut trailing = [0_u8; 1];
        loop {
            match self.read(&mut trailing) {
                Ok(0) => break,
                Ok(_) => return Err(SignalFileRefusal::TrailingBytes),
                Err(error) if error.kind() == ErrorKind::Interrupted => (),
                Err(error) => return Err(SignalFileRefusal::Unreadable(error.kind())),
            }
        }
        Signal::<T>::from(Vec::from(body))
            .restore_within(depth)
            .map_err(SignalFileRefusal::Unrestorable)
    }
}

/// A signal file at one path.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignalFile {
    path: PathBuf,
}

impl From<PathBuf> for SignalFile {
    fn from(path: PathBuf) -> Self {
        Self { path }
    }
}

impl SignalFile {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The sibling the file is written to whole before it replaces this one.
    pub fn next_path(&self) -> PathBuf {
        let mut name = OsString::from(self.path.as_os_str());
        name.push(SIGNAL_FILE_NEXT_ENDING);
        PathBuf::from(name)
    }

    /// Write `value` whole to the `.next` sibling, then rename it into place.
    /// A write that fails tries to remove the sibling and leaves the file as it was.
    pub fn write<T>(&self, value: &T) -> Result<(), SignalFileRefusal>
    where
        T: Contracted + Signalizable,
    {
        self.write_within(value, FrameCapacity::default())
    }

    /// As [`SignalFile::write`], under a stated capacity.
    pub fn write_within<T>(
        &self,
        value: &T,
        capacity: FrameCapacity,
    ) -> Result<(), SignalFileRefusal>
    where
        T: Contracted + Signalizable,
    {
        let next = self.next_path();
        let written = self.written_to(&next, value, capacity);
        if written.is_err() {
            Self::discard_staged_write(&next);
        }
        written
    }

    /// At startup, before any writer uses the file, discard the staged write
    /// and read only the final file. Cleanup errors are reported without
    /// preventing the read.
    pub fn read_at_startup<T>(&self) -> Result<T, SignalFileRefusal>
    where
        T: Contracted,
        Signal<T>: Restorable<T>,
    {
        Self::discard_staged_write(&self.next_path());
        self.read()
    }

    /// Read the file at this path as `T`, and as nothing else.
    pub fn read<T>(&self) -> Result<T, SignalFileRefusal>
    where
        T: Contracted,
        Signal<T>: Restorable<T>,
    {
        self.read_within(FrameCapacity::default(), SignalDepth::default())
    }

    /// As [`SignalFile::read`], under a stated capacity and depth.
    pub fn read_within<T>(
        &self,
        capacity: FrameCapacity,
        depth: SignalDepth,
    ) -> Result<T, SignalFileRefusal>
    where
        T: Contracted,
        Signal<T>: Restorable<T>,
    {
        let mut file =
            File::open(&self.path).map_err(|error| SignalFileRefusal::Unreadable(error.kind()))?;
        file.read_signal_file_within(capacity, depth)
    }

    fn discard_staged_write(next: &Path) {
        if let Err(error) = std::fs::remove_file(next)
            && error.kind() != ErrorKind::NotFound
        {
            eprintln!("signal file: {} not removed: {error}", next.display());
        }
    }

    fn written_to<T>(
        &self,
        next: &Path,
        value: &T,
        capacity: FrameCapacity,
    ) -> Result<(), SignalFileRefusal>
    where
        T: Contracted + Signalizable,
    {
        let unwritable = |error: io::Error| SignalFileRefusal::Unwritable(error.kind());
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(next)
            .map_err(unwritable)?;
        file.write_signal_file_within(value, capacity)?;
        file.sync_all().map_err(unwritable)?;
        std::fs::rename(next, &self.path).map_err(unwritable)
    }
}
