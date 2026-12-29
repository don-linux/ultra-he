use crate::error::{Error, Result};
use crate::frame::{self, parse_reply, prepend_report_id};
use crate::link::{self, Link};

pub enum Read {
    Timeout,
    Data(Vec<u8>),
}

pub trait Io {
    fn link(&self) -> &Link;
    fn write(&mut self, report_with_id: &[u8]) -> Result<()>;
    fn read(&mut self, timeout_ms: i32) -> Result<Read>;
}

pub struct Endpoint<T: Io> {
    pub io: T,
}

impl<T: Io> Endpoint<T> {
    pub fn new(io: T) -> Self {
        Self { io }
    }

    pub fn write_frame(&mut self, frame: &[u8]) -> Result<()> {
        let cmd = *frame.get(1).ok_or(Error::Protocol("trama corta"))?;
        frame::ensure_allowed(cmd)?;
        link::accept_frame(self.io.link(), frame)?;
        self.io.write(&prepend_report_id(frame))
    }

    fn read_chunk(&mut self, request: &[u8]) -> Result<Vec<u8>> {
        let (cmd, offset, expected) = request_fields(request)?;
        for _ in 0..3 {
            self.write_frame(request)?;
            match self.io.read(500)? {
                Read::Timeout => continue,
                Read::Data(buf) => {
                    let payload = parse_reply(&buf, cmd, offset)?;
                    if payload.len() != expected {
                        return Err(Error::BadLength {
                            what: "trozo",
                            got: payload.len(),
                            expected,
                        });
                    }
                    return Ok(payload.to_vec());
                }
            }
        }
        Err(Error::Timeout)
    }

    pub fn read_table(&mut self, cmd: u8, total: usize) -> Result<Vec<u8>> {
        let requests = frame::read_requests(self.io.link().frame_len, cmd, total)?;
        let mut out = vec![0u8; total];
        for request in requests {
            let (_, offset, expected) = request_fields(&request)?;
            let payload = self.read_chunk(&request)?;
            let start = usize::from(offset);
            let end = start + payload.len();
            if payload.len() != expected || end > out.len() {
                return Err(Error::BadLength {
                    what: "trozo",
                    got: payload.len(),
                    expected,
                });
            }
            out[start..end].copy_from_slice(&payload);
        }
        Ok(out)
    }

    pub fn write_table(&mut self, cmd: u8, data: &[u8]) -> Result<()> {
        let frames = frame::paginate(self.io.link().frame_len, cmd, data)?;
        for frame in frames {
            self.write_frame(&frame)?;
            let (_, offset, _) = request_fields(&frame)?;
            match self.io.read(500) {
                Ok(Read::Data(buf)) => {
                    parse_reply(&buf, cmd, offset)?;
                }
                Ok(Read::Timeout) => return Err(Error::Timeout),
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

fn request_fields(request: &[u8]) -> Result<(u8, u16, usize)> {
    if request.len() < frame::HEADER {
        return Err(Error::Protocol("petición corta"));
    }
    Ok((
        request[1],
        u16::from_le_bytes([request[3], request[4]]),
        usize::from(request[2]),
    ))
}
