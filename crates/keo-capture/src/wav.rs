//! A WAV file that is valid at every moment, so a crash keeps what was recorded so far.
use keo_core::Result;
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

pub struct Wav { f: BufWriter<File>, channels: u16, rate: u32, bytes: u32, marked: u32 }
impl Wav {
    /// 24-bit sound.
    pub fn new(path: &Path, rate: u32, channels: u16) -> Result<Self> {
        let mut w = Self { f: BufWriter::new(File::create(path)?), channels, rate, bytes: 0, marked: 0 };
        w.header()?;
        Ok(w)
    }
    fn header(&mut self) -> Result<()> {
        let (block, mut h) = (self.channels * 3, Vec::with_capacity(44));
        h.extend(b"RIFF"); h.extend((36 + self.bytes).to_le_bytes()); h.extend(b"WAVEfmt "); h.extend(16u32.to_le_bytes()); h.extend(1u16.to_le_bytes()); h.extend(self.channels.to_le_bytes());
        h.extend(self.rate.to_le_bytes()); h.extend((self.rate * block as u32).to_le_bytes()); h.extend(block.to_le_bytes()); h.extend(24u16.to_le_bytes()); h.extend(b"data"); h.extend(self.bytes.to_le_bytes());
        self.f.seek(SeekFrom::Start(0))?;
        self.f.write_all(&h)?;
        self.f.seek(SeekFrom::Start(44 + self.bytes as u64))?;
        self.f.flush()?;
        self.marked = self.bytes;
        Ok(())
    }
    pub fn write(&mut self, samples: &[f32]) -> Result<()> {
        for s in samples { let v = (s.clamp(-1.0, 1.0) as f64 * 8_388_607.0).round() as i32; self.f.write_all(&v.to_le_bytes()[..3])?; }
        self.bytes += samples.len() as u32 * 3;
        // Put the right length in the file about once a second.
        if self.bytes - self.marked >= self.rate * self.channels as u32 * 3 { self.header()?; }
        Ok(())
    }
    pub fn seconds(&self) -> f64 { self.bytes as f64 / (self.rate * self.channels as u32 * 3) as f64 }
    pub fn finish(mut self) -> Result<f64> {
        if self.bytes % 2 == 1 { self.f.write_all(&[0])?; }
        self.header()?;
        self.f.get_ref().sync_all()?;
        Ok(self.seconds())
    }
}
