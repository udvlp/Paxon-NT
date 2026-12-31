//! Robust Packet (RPR) of SCS, for HF: AX.25 frames in packets of their own, without HDLC, on
//! eight carriers from 1290 to 1710 Hz with 50 baud each.
//!
//! The carriers are differentially phase-modulated, each against its own unmodulated run, with
//! root-raised-cosine pulses (roll-off 0.2). A packet has a reference symbol, a preamble (time
//! and frequency), a header that names its speed and length, and the data with a convolutional
//! code over all carriers and the whole packet: [`Speed::R300`] with one bit per carrier and
//! symbol at rate 1/2, [`Speed::R600`] with two at rate 3/4. Several frames of a connection
//! share a packet. Each packet tells the other station with which speed it is received best;
//! frames of connections go with that speed, UI frames with the one of the mode.
//!
//! Written from an examination of the method (its inventor, Hans-Peter Helfert, DL6MAA, agrees
//! that Paxon has it); the code is Paxon's own. How each part works is described in its module.

mod code;
mod iterate;
mod links;
mod packet;
mod receive;
mod transmit;

pub(crate) use links::Links;
pub(crate) use receive::{RATE, Receiver};
pub(crate) use transmit::{steady, transmission};

/// How the data of a packet go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Speed {
    /// Two phases, code rate 1/2: 200 bit/s.
    #[default]
    R300,
    /// Four phases, code rate 3/4: 600 bit/s.
    R600,
}

/// What a packet received says about the speeds between its sender and us.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Speeds {
    /// The speed the sender wants to hear.
    pub wanted: Speed,
    /// The speed that the way the packet came in recommends to the sender.
    pub advised: Speed,
}

/// The carriers of the signal, the first one's distance from the middle and the distance
/// between them in Hz.
const CARRIERS: usize = 8;
const MIDDLE: f32 = 1500.0;
const FIRST: f32 = -210.0;
const SPACING: f32 = 60.0;
/// The outer carriers in Hz.
pub const EDGES: [u16; 2] = [1290, 1710];
/// The symbols per second.
const BAUD: u32 = 50;
/// The roll-off of the pulses, and how many symbols a pulse is long.
const ROLL_OFF: f32 = 0.2;
const SPAN: usize = 10;

/// A complex number.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Complex {
    re: f32,
    im: f32,
}

impl Complex {
    /// Length 1 at the angle of `turns`.
    fn turn(turns: f32) -> Complex {
        let (im, re) = (std::f32::consts::TAU * turns).sin_cos();
        Complex { re, im }
    }

    fn conj(self) -> Complex {
        Complex { re: self.re, im: -self.im }
    }

    fn abs(self) -> f32 {
        self.re.hypot(self.im)
    }

    /// The square of the length.
    fn power(self) -> f32 {
        self.re * self.re + self.im * self.im
    }

    /// The angle in turns, -0.5..0.5.
    fn turns(self) -> f32 {
        self.im.atan2(self.re) / std::f32::consts::TAU
    }
}

impl std::ops::Mul for Complex {
    type Output = Complex;
    fn mul(self, o: Complex) -> Complex {
        Complex { re: self.re * o.re - self.im * o.im, im: self.re * o.im + self.im * o.re }
    }
}

impl std::ops::Mul<f32> for Complex {
    type Output = Complex;
    fn mul(self, x: f32) -> Complex {
        Complex { re: self.re * x, im: self.im * x }
    }
}

impl std::ops::AddAssign for Complex {
    fn add_assign(&mut self, o: Complex) {
        self.re += o.re;
        self.im += o.im;
    }
}

#[cfg(test)]
mod tests;
