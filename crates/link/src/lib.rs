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

/// The two directions of an open connection.
struct Streams {
    /// The data from the emulator.
    input: Box<dyn Read + Send>,
    /// The data for the emulator.
    output: Box<dyn Write + Send>,
    /// Waits for the end of the emulator and gives its error message, after the input ended.
    reason: Box<dyn FnOnce() -> String + Send>,
}

/// A message that a [`Link`] carries.
pub trait Unit: Sized + Send + 'static {
    /// Reads the next message. The result is `None` at the end of the data.
    ///
    /// - `input`: the data.
    fn read(input: &mut impl BufRead) -> io::Result<Option<Self>>;

    /// Writes the message.
    ///
    /// - `output`: the connection.
    fn write(self, output: &mut impl Write) -> io::Result<()>;
}

/// One line of text.
impl Unit for String {
    fn read(input: &mut impl BufRead) -> io::Result<Option<Self>> {
        input.lines().next().transpose()
    }

    fn write(mut self, output: &mut impl Write) -> io::Result<()> {
        // The line and its end go out together, and thus in one packet.
        self.push('\n');
        output.write_all(self.as_bytes())
    }
}

/// The bytes that came together.
impl Unit for Vec<u8> {
    fn read(input: &mut impl BufRead) -> io::Result<Option<Self>> {
        let data = input.fill_buf()?.to_vec();
        input.consume(data.len());
        Ok((!data.is_empty()).then_some(data))
    }

    fn write(self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&self)
    }
}

/// Writes messages until the link goes away. Then the output closes, and the emulator sees this.
///
/// - `output`: the data for the emulator.
/// - `messages`: the messages.
fn write(mut output: impl Write, messages: Receiver<impl Unit>) {
    for message in messages {
        if message.write(&mut output).and_then(|()| output.flush()).is_err() {
            break;
        }
    }
}

/// A connection that uses one thread for each direction. Thus the window never waits.
///
/// The connection ends when this object goes away.
pub struct Link<T = String> {
    messages: Sender<T>,
    signals: Receiver<Signal<T>>,
}

impl<T: Unit> Link<T> {
    /// Makes a link. A new thread opens the connection, because this can need some seconds.
    ///
    /// - `open`: opens the connection.
    /// - `wake`: a function that the link calls after each new signal. A window uses it to draw
    ///   again.
    fn new(
        open: impl FnOnce() -> io::Result<Streams> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let (messages, to_write) = channel();
        let (sender, signals) = channel();
        thread::spawn(move || {
            let reason = match open() {
                Ok(Streams { input, output, reason }) => {
                    thread::spawn(move || write(output, to_write));
                    let mut input = BufReader::new(input);
                    while let Ok(Some(message)) = T::read(&mut input) {
                        if sender.send(Signal::Message(message)).is_err() {
                            return;
                        }
                        wake();
                    }
                    reason()
                }
                Err(error) => error.to_string(),
            };
            let _ = sender.send(Signal::Closed(reason));
            wake();
        });
        Self { messages, signals }
    }

    /// Connects to an emulator that runs. An error comes as the signal `Closed`.
    ///
    /// - `address`: the host and the port, such as `localhost:4000`.
    /// - `wake`: a function that the link calls after each new signal.
    pub fn connect(address: &str, wake: impl Fn() + Send + 'static) -> Self {
        let address = address.to_owned();
        Self::new(move || open(&address), wake)
    }
}

impl Link {
    /// Starts an emulator for this client.
    ///
    /// The emulator ends after the client closes the link. It writes the data of its devices
    /// first.
    ///
    /// - `program`: the emulator.
    /// - `configuration`: the configuration file. The file names in it are relative to its directory,
    ///   which becomes the current directory.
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
        if let Some(directory) = base_directory(&configuration) {
            command.current_dir(directory);
        }
        hide_window(&mut command);
        let mut child =
            command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let missing = || io::Error::other("the emulator has no standard streams");
        let input = child.stdout.take().ok_or_else(missing)?;
        let output = child.stdin.take().ok_or_else(missing)?;
        let errors = child.stderr.take().ok_or_else(missing)?;
        let streams = Streams {
            input: Box::new(input),
            output: Box::new(output),
            reason: Box::new(collect(child, errors)),
        };
        Ok(Self::new(|| Ok(streams), wake))
    }
}

/// Returns the directory for the relative file names in a configuration. This is the directory of
/// the file. But systems for Hyperion, such as TK4-, have their configurations in the directory
/// `conf`, and the names are relative to the directory above it.
///
/// - `configuration`: the absolute path of the configuration file.
fn base_directory(configuration: &Path) -> Option<&Path> {
    let directory = configuration.parent()?;
    if directory.ends_with("conf") { directory.parent() } else { Some(directory) }
}

/// Opens a TCP connection.
///
/// - `address`: the host and the port.
fn open(address: &str) -> io::Result<Streams> {
    let mut result = Err(io::Error::new(io::ErrorKind::NotFound, "the host has no address"));
    for address in address.to_socket_addrs()? {
        result = TcpStream::connect_timeout(&address, CONNECT_LIMIT);
        if result.is_ok() {
            break;
        }
    }
    let stream = result?;
    stream.set_nodelay(true)?;
    Ok(Streams {
        input: Box::new(stream.try_clone()?),
        output: Box::new(Closing(stream)),
        reason: Box::new(String::new),
    })
}

impl<T: Unit> Transport<T> for Link<T> {
    fn send(&mut self, message: T) {
        // If the connection ended, the signal `Closed` tells this.
        let _ = self.messages.send(message);
    }

    fn receive(&mut self) -> Option<Signal<T>> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_relative_to_the_system() {
        for (file, directory) in [("/tk4/conf/tk4-.cnf", "/tk4"), ("/mvs/machine.toml", "/mvs")] {
            assert_eq!(base_directory(file.as_ref()), Some(directory.as_ref()));
        }
    }
}
