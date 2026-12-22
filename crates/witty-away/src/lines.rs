//! What the node writes, taken apart into what it says.

use std::io;
use std::pin::Pin;
use std::sync::mpsc::Sender;
use std::task::{Context, Poll};

use tokio::io::AsyncWrite;

use crate::Heard;

pub struct Lines {
    tell: Sender<Heard>,
    wake: Box<dyn Fn() + Send>,
    part: Vec<u8>,
}

impl Lines {
    pub fn new(tell: Sender<Heard>, wake: impl Fn() + Send + 'static) -> Self {
        Self { tell, wake: Box::new(wake), part: Vec::new() }
    }

    pub fn failed(&self, words: &str) {
        self.say(Heard::Error { message: words.into(), fatal: true });
    }

    fn say(&self, heard: Heard) -> bool {
        let there = self.tell.send(heard).is_ok();
        (self.wake)();
        there
    }
}

impl AsyncWrite for Lines {
    fn poll_write(mut self: Pin<&mut Self>, _: &mut Context<'_>, more: &[u8]) -> Poll<io::Result<usize>> {
        for byte in more {
            if *byte != b'\n' {
                self.part.push(*byte);
                continue;
            }
            let line = std::mem::take(&mut self.part);
            match serde_json::from_slice(&line) {
                Ok(heard) => {
                    if !self.say(heard) {
                        return Poll::Ready(Err(io::ErrorKind::BrokenPipe.into()));
                    }
                }
                // Not the words themselves: they may hold a secret.
                Err(error) => log::warn!("The connection from away said something that can't be read: {error}"),
            }
        }
        Poll::Ready(Ok(more.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}
