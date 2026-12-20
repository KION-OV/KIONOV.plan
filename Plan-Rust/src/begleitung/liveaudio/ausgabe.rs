//! WinMM owns the header and the full PCM buffer until Unprepare succeeds.
use std::{collections::VecDeque, mem::size_of, ptr};
use windows_sys::Win32::Media::Audio::*;
const LEN: u32 = size_of::<WAVEHDR>() as u32;
struct Block {
    header: WAVEHDR,
    _pcm: Vec<u8>,
}
pub(super) struct Speaker {
    device: HWAVEOUT,
    pending: VecDeque<*mut Block>,
}
impl Speaker {
    pub fn new() -> Result<Self, String> {
        let mut device = ptr::null_mut();
        let fmt = WAVEFORMATEX {
            wFormatTag: 1,
            nChannels: 1,
            nSamplesPerSec: 16000,
            nAvgBytesPerSec: 32000,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        // SAFETY: gültiges PCM-Format, kein Callback.
        if unsafe { waveOutOpen(&mut device, WAVE_MAPPER, &fmt, 0, 0, 0) } != 0 {
            return Err("GPT-Live · Windows-Audioausgabe nicht verfügbar.".into());
        }
        Ok(Self {
            device,
            pending: VecDeque::new(),
        })
    }
    fn release(&mut self) {
        while let Some(&block) = self.pending.front() {
            // SAFETY: Der Zeiger bleibt stabil. Bei noch laufender Wiedergabe
            // verweigert WinMM die Freigabe. Dann bleibt der Block in der Liste.
            unsafe {
                if waveOutUnprepareHeader(self.device, ptr::addr_of_mut!((*block).header), LEN) != 0
                {
                    break;
                }
                self.pending.pop_front();
                drop(Box::from_raw(block));
            }
        }
    }
    pub fn play(&mut self, mut pcm: Vec<u8>) -> Result<(), String> {
        if pcm.is_empty() {
            return Ok(());
        }
        self.release();
        if self.pending.len() >= 120 {
            return Err("GPT-Live · Wiedergabe verzögert.".into());
        }
        let header = WAVEHDR {
            lpData: pcm.as_mut_ptr(),
            dwBufferLength: pcm.len() as u32,
            ..Default::default()
        };
        let raw = Box::into_raw(Box::new(Block { header, _pcm: pcm }));
        // SAFETY: Block und Samples sind bis zum Unprepare im Besitz der Warteschlange.
        unsafe {
            let h = ptr::addr_of_mut!((*raw).header);
            if waveOutPrepareHeader(self.device, h, LEN) != 0 {
                drop(Box::from_raw(raw));
                return Err("GPT-Live · Audiopuffer fehlt.".into());
            }
            self.pending.push_back(raw);
            if waveOutWrite(self.device, h, LEN) != 0 {
                return Err("GPT-Live · Audioausgabe gestoppt.".into());
            }
        }
        Ok(())
    }
}
impl Drop for Speaker {
    fn drop(&mut self) {
        // SAFETY: nur dieser Thread hält den Handle. Bei einem Treiberfehler
        // bleiben noch belegte Puffer absichtlich im Besitz des Treibers.
        unsafe {
            waveOutReset(self.device);
        }
        self.release();
        unsafe {
            waveOutClose(self.device);
        }
    }
}
