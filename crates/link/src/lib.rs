// SPDX-License-Identifier: AGPL-3.0-only
//! The connections of the desktop program to an emulator: a process or a TCP port.

use gui_protocol::{Signal, Transport};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

/// The time to wait for a TCP connection.
const CONNECT_LIMIT: Duration = Duration::from_secs(5);

/// The largest text that the client keeps from the standard error output.
const ERROR_LIMIT: u64 = 64 * 1024;

/// A connection that uses one thread for each direction. Thus the window never waits.
///
/// The connection ends when this object goes away.
pub struct Link {
    lines: Sender<String>,
    signals: Receiver<Signal>,
}

impl Link {
    /// Makes a link from two streams.
    ///
    /// - `input`: the data from the emulator.
    /// - `output`: the data for the emulator.
    /// - `reason`: waits for the end of the emulator and gives its error message. The link calls
    ///   it after the input ended.
    /// - `wake`: a function that the link calls after each new signal. A window uses it to draw
    ///   again.
    fn new(
        input: impl Read + Send + 'static,
        mut output: impl Write + Send + 'static,
        reason: impl FnOnce() -> String + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let (lines, to_write) = channel::<String>();
        let (sender, signals) = channel();
        thread::spawn(move || {
            // The loop ends with the link. Then the output closes, and the emulator sees this.
            for mut line in to_write {
                line.push('\n');
                if output.write_all(line.as_bytes()).and_then(|()| output.flush()).is_err() {
                    break;
                }
            }
        });
        thread::spawn(move || {
            for line in BufReader::new(input).lines().map_while(Result::ok) {
                if sender.send(Signal::Message(line)).is_err() {
                    return;
                }
                wake();
            }
            let _ = sender.send(Signal::Closed(reason()));
            wake();
        });
        Self { lines, signals }
    }

    /// Starts an emulator for this client.
    ///
    /// The emulator ends after the client closes the link. It writes the data of its devices
    /// first.
    ///
    /// - `program`: the emulator.
    /// - `configuration`: the configuration file. Its directory becomes the current directory,
    ///   because the file names in a configuration are usually relative to it.
    /// - `wake`: a function that the link calls after each new signal.
    pub fn start(
        program: &Path,
        configuration: &Path,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        // The name must be correct also after the change of the directory.
        let configuration = std::path::absolute(configuration)?;
        let mut command = Command::new(program);
        command.arg("--config").arg(&configuration).args(["--control", "stdio"]);
        if let Some(directory) = configuration.parent() {
            command.current_dir(directory);
        }
        hide_window(&mut command);
        let mut child =
            command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let missing = || io::Error::other("the emulator has no standard streams");
        let input = child.stdout.take().ok_or_else(missing)?;
        let output = child.stdin.take().ok_or_else(missing)?;
        let errors = child.stderr.take().ok_or_else(missing)?;
        Ok(Self::new(input, output, collect(child, errors), wake))
    }

    /// Connects to an emulator that runs.
    ///
    /// - `address`: the host and the port, such as `localhost:4000`.
    /// - `wake`: a function that the link calls after each new signal.
    pub fn connect(address: &str, wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        let mut result = Err(io::Error::new(io::ErrorKind::NotFound, "the host has no address"));
        for address in address.to_socket_addrs()? {
            result = TcpStream::connect_timeout(&address, CONNECT_LIMIT);
            if result.is_ok() {
                break;
            }
        }
        let stream = result?;
        stream.set_nodelay(true)?;
        Ok(Self::new(stream.try_clone()?, Closing(stream), String::new, wake))
    }
}

impl Transport for Link {
    fn send(&mut self, message: String) {
        // If the connection ended, the signal `Closed` tells this.
        let _ = self.lines.send(message);
    }

    fn receive(&mut self) -> Option<Signal> {
        self.signals.try_recv().ok()
    }
}

/// The output of a TCP connection. It ends the connection when the client goes away, because the
/// reader has a copy of the stream.
struct Closing(TcpStream);

impl Write for Closing {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.write(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Drop for Closing {
    fn drop(&mut self) {
        // An error tells that the connection ended before.
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

/// Reads the error messages of the emulator, and returns a function that waits for its end and
/// gives these messages.
///
/// - `child`: the emulator.
/// - `errors`: its standard error output.
fn collect(mut child: Child, mut errors: impl Read + Send + 'static) -> impl FnOnce() -> String {
    let reader = thread::spawn(move || {
        let mut text = Vec::new();
        let _ = errors.by_ref().take(ERROR_LIMIT).read_to_end(&mut text);
        // The emulator must not wait because nobody reads the rest.
        let _ = io::copy(&mut errors, &mut io::sink());
        text
    });
    move || {
        let status = child.wait();
        let text = reader.join().unwrap_or_default();
        let text = String::from_utf8_lossy(&text).trim().to_owned();
        match status {
            Ok(status) if text.is_empty() && !status.success() => {
                format!("the emulator ended with {status}")
            }
            _ => text,
        }
    }
}

/// Prevents a console window for the emulator.
///
/// - `command`: the command that starts it.
#[cfg(windows)]
fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

/// Does nothing. Only Windows makes a console window for a program.
#[cfg(not(windows))]
fn hide_window(_: &mut Command) {}
