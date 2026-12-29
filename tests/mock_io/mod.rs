use hekit::endpoint::{Io, Read};
use hekit::error::{Error, Result};
use hekit::frame;
use hekit::link::Link;

#[derive(Debug)]
pub struct MockIo {
    pub link: Link,
    pub frames: Vec<Vec<u8>>,
    pub timeouts: u32,
    pub fatal: bool,
    /// Si está puesto, la respuesta trae como mucho estos bytes de payload.
    pub reply_len: Option<usize>,
    pub tables: Vec<(u8, Vec<u8>)>,
}

impl MockIo {
    pub fn wired() -> Self {
        Self {
            link: Link::wired(),
            frames: Vec::new(),
            timeouts: 0,
            fatal: false,
            reply_len: None,
            tables: Vec::new(),
        }
    }

    pub fn with_table(mut self, cmd: u8, data: Vec<u8>) -> Self {
        self.tables.push((cmd, data));
        self
    }

    fn table_payload(&self, cmd: u8, offset: usize, len: usize) -> Vec<u8> {
        let stored = self
            .tables
            .iter()
            .rev()
            .find(|(id, _)| same_table(*id, cmd));
        let Some((_, data)) = stored else {
            return vec![0u8; len];
        };
        let end = (offset + len).min(data.len());
        let mut out = vec![0u8; len];
        if offset < data.len() {
            let n = end - offset;
            out[..n].copy_from_slice(&data[offset..end]);
        }
        out
    }
}

impl Io for MockIo {
    fn link(&self) -> &Link {
        &self.link
    }

    fn write(&mut self, report_with_id: &[u8]) -> Result<()> {
        if report_with_id.first() != Some(&0x00) {
            return Err(Error::Protocol("el report id no es 0"));
        }
        let frame = report_with_id[1..].to_vec();
        if frame.first() == Some(&frame::REQ_MAGIC) && frame.len() > 2 && frame[2] > 0 {
            let cmd = frame[1];
            if cmd >= 0x20 {
                let offset = u16::from_le_bytes([frame[3], frame[4]]) as usize;
                let len = frame[2] as usize;
                let payload = frame[8..8 + len].to_vec();
                if let Some((_, data)) = self
                    .tables
                    .iter_mut()
                    .rev()
                    .find(|(id, _)| same_table(*id, cmd))
                {
                    if data.len() < offset + len {
                        data.resize(offset + len, 0);
                    }
                    data[offset..offset + len].copy_from_slice(&payload);
                } else {
                    let mut data = vec![0u8; offset + len];
                    data[offset..].copy_from_slice(&payload);
                    self.tables.push((cmd, data));
                }
            }
        }
        self.frames.push(frame);
        Ok(())
    }

    fn read(&mut self, _timeout_ms: i32) -> Result<Read> {
        if self.fatal {
            return Err(Error::Io("lectura cortada".into()));
        }
        if self.timeouts > 0 {
            self.timeouts -= 1;
            return Ok(Read::Timeout);
        }
        let Some(request) = self.frames.last() else {
            return Ok(Read::Timeout);
        };
        let cmd = request[1];
        let len = request[2] as usize;
        let offset = u16::from_le_bytes([request[3], request[4]]) as usize;
        let mut payload = self.table_payload(cmd, offset, len);
        if let Some(limit) = self.reply_len {
            payload.truncate(limit);
        }
        let mut reply = vec![0u8; request.len()];
        reply[0] = frame::REP_MAGIC;
        reply[1] = cmd;
        reply[2] = payload.len() as u8;
        reply[3] = request[3];
        reply[4] = request[4];
        reply[6] = request[6];
        reply[8..8 + payload.len()].copy_from_slice(&payload);
        Ok(Read::Data(reply))
    }
}

/// El mismo par GET/SET, sin máscara de nibble.
fn same_table(stored: u8, cmd: u8) -> bool {
    if stored == cmd {
        return true;
    }
    match (frame::get_for(stored), frame::get_for(cmd)) {
        (Ok(get), _) if get == cmd => true,
        (_, Ok(get)) if get == stored => true,
        _ => false,
    }
}
