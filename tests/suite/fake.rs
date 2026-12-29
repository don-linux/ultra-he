//! Un teclado de mentira que contesta como el firmware 1.55: no comprueba límites, borra
//! una página de flash por trama y se queda mudo mientras calibra.

use std::collections::VecDeque;
use std::time::Duration;

use ultra_he::Result;
use ultra_he::device::{Frame, Keyboard, Link, Transport};
use ultra_he::model::{Key, Layer, factory_action, keys};

pub const KEYS: usize = 0x9600;
pub const LIGHT: usize = 0x9800;
pub const COLORS: usize = 0x9A00;
pub const MACROS: usize = 0x9C00;
pub const FN: usize = 0xB000;
pub const DKS: usize = 0xB200;
pub const ACTUATION: usize = 0xB600;
pub const GLOBALS: usize = 0x9200;
const IDENTITY: usize = 0x9000;
/// Donde vuelve a haber código, detrás de las macros y detrás de la actuación.
const CODE: [std::ops::Range<usize>; 2] = [0xAE10..0xB000, 0xBA00..0xC000];

pub struct Fake {
    pub link: Link,
    pub flash: Vec<u8>,
    /// La luz activa, que Fn cambia sin tocar la guardada.
    pub light: Option<[u8; 12]>,
    /// Órdenes recibidas: comando, offset y largo.
    pub seen: Vec<(u8, usize, usize)>,
    pub calibrating: bool,
    /// Respuestas que se pierden antes de contestar una.
    pub lose: usize,
    /// Reportes que llegan delante de cada respuesta.
    pub noise: Vec<Vec<u8>>,
    /// Cambia un bit de cada byte que se graba.
    pub broken_flash: bool,
    pub queue: VecDeque<Vec<u8>>,
}

impl Fake {
    pub fn new(link: Link) -> Self {
        let mut flash = vec![0; 0xC000];
        flash[IDENTITY + 4..IDENTITY + 10].copy_from_slice(&[0x45, 0x0C, 0xA2, 0x80, 0x55, 0x01]);
        flash[IDENTITY + 17] = 0x10;
        flash[GLOBALS..GLOBALS + 16]
            .copy_from_slice(&[0, 0, 0, 1, 0, 6, 0, 0, 20, 20, 0, 1, 0, 0, 1, 1]);
        flash[LIGHT..LIGHT + 12].copy_from_slice(&[11, 255, 255, 255, 0, 0, 0, 0, 1, 5, 3, 0]);
        for code in CODE {
            flash[code].fill(0xC0);
        }
        Self {
            link,
            flash,
            light: None,
            seen: Vec::new(),
            calibrating: false,
            lose: 0,
            noise: Vec::new(),
            broken_flash: false,
            queue: VecDeque::new(),
        }
    }

    pub fn keyboard(&mut self) -> Keyboard<&mut Self> {
        Keyboard::new(self.link, self)
    }

    pub fn code_is_intact(&self) -> bool {
        CODE.into_iter()
            .all(|code| self.flash[code].iter().all(|byte| *byte == 0xC0))
    }

    /// Las escrituras recibidas.
    pub fn writes(&self) -> Vec<(u8, usize, usize)> {
        let write = |(command, ..): &&(u8, usize, usize)| (0x21..=0x28).contains(command);
        self.seen.iter().filter(write).copied().collect()
    }

    fn table(command: u8) -> Option<usize> {
        Some(match command & 0x0F {
            1 => GLOBALS,
            2 => KEYS,
            3 => LIGHT,
            4 => COLORS,
            5 => MACROS,
            6 => FN,
            7 => ACTUATION,
            8 => DKS,
            _ => return None,
        })
    }

    fn read(&self, command: u8, at: usize, len: usize) -> Vec<u8> {
        let mut bytes = self.flash[at..at + len].to_vec();
        if command == 0x13 {
            let mut active = self.light.unwrap_or_else(|| *bytes.first_chunk().unwrap());
            // Como informa el firmware: apagada es 21, y el color guardado, blanco multicolor.
            if active[0] == 0 {
                active[0] = 21;
            }
            active[1..4].fill(255);
            active[8] = 1;
            bytes.copy_from_slice(&active[..len]);
        }
        if command == 0x16 && self.link == Link::Cable {
            for (index, record) in (at - FN..).step_by(4).zip(bytes.as_chunks_mut().0) {
                let key = keys()
                    .iter()
                    .find(|key| usize::from(key.index) * 4 == index);
                if let Some(key) = key.filter(|_| *record == [0; 4]) {
                    *record = factory(key);
                }
            }
        }
        bytes
    }
}

pub fn factory(key: &Key) -> [u8; 4] {
    factory_action(Layer::Fn, key).encode()
}

impl Transport for &mut Fake {
    fn send(&mut self, frame: &Frame) -> Result<()> {
        let request = frame.bytes();
        assert_eq!(request.len(), self.link.frame_size());
        assert_eq!(request[0], 0xAA);
        let (command, len) = (request[1], usize::from(request[2]));
        let offset = usize::from(u16::from_le_bytes([request[3], request[4]]));
        self.seen.push((command, offset, len));
        let mut reply = request.to_vec();
        reply[0] = 0x55;
        match command {
            0x10 => reply[8..8 + len].copy_from_slice(&self.flash[IDENTITY + offset..][..len]),
            0x11..=0x18 => {
                let at = Fake::table(command).unwrap() + offset;
                reply[8..8 + len].copy_from_slice(&self.read(command, at, len));
            }
            0x21..=0x28 => {
                let at = Fake::table(command).unwrap() + offset;
                let flip = u8::from(self.broken_flash);
                for (place, byte) in self.flash[at..at + len].iter_mut().zip(&request[8..]) {
                    *place = byte ^ flip;
                }
                if command == 0x23 {
                    self.light = None;
                }
            }
            0x64 => self.calibrating = true,
            0x65 => self.calibrating = false,
            _ => panic!("el firmware haría algo que Ultra HE no debe pedir: {command:02X}"),
        }
        self.queue.extend(self.noise.iter().cloned());
        if self.lose > 0 {
            self.lose -= 1;
        } else {
            self.queue.push_back(reply);
        }
        Ok(())
    }

    fn receive(&mut self, _wait: Duration) -> Result<Option<Vec<u8>>> {
        Ok(self.queue.pop_front())
    }
}
