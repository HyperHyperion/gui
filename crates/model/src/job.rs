// SPDX-License-Identifier: AGPL-3.0-only
//! Requests that depend on each other.

use gui_protocol::Request;
use std::collections::VecDeque;

/// Some requests, one after the other. The first error ends the job.
#[derive(Debug, Default)]
pub(crate) struct Job {
    /// The request without an answer.
    current: Option<Request>,
    /// The next requests.
    waiting: VecDeque<Request>,
    /// The result after the end.
    result: Option<Result<(), String>>,
}

impl Job {
    /// Starts new requests. The result is the first one.
    ///
    /// - `requests`: the requests.
    pub fn start(&mut self, requests: Vec<Request>) -> Option<Request> {
        *self = Self { waiting: requests.into(), ..Self::default() };
        self.next()
    }

    /// Returns true if the job did not end.
    pub fn is_active(&self) -> bool {
        self.current.is_some()
    }

    /// Returns the result one time after the end.
    pub fn take_result(&mut self) -> Option<Result<(), String>> {
        self.result.take()
    }

    /// Uses an answer. The result is the next request.
    ///
    /// - `request`: the request of the answer. A request of a different part has no effect.
    /// - `error`: the reason if the request was not successful.
    pub fn answer(&mut self, request: &Request, error: Option<&str>) -> Option<Request> {
        if self.current.as_ref() != Some(request) {
            return None;
        }
        if let Some(error) = error {
            self.stop(error);
            return None;
        }
        self.next()
    }

    /// Ends the job with an error. This has no effect if there is no job.
    ///
    /// - `error`: the reason.
    pub fn stop(&mut self, error: &str) {
        if self.current.take().is_some() {
            self.waiting.clear();
            self.result = Some(Err(error.to_owned()));
        }
    }

    /// Goes to the next request, or to the end.
    fn next(&mut self) -> Option<Request> {
        self.current = self.waiting.pop_front();
        if self.current.is_none() {
            self.result = Some(Ok(()));
        }
        self.current.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the request for a command.
    fn command(line: &str) -> Request {
        Request::Command { line: line.into() }
    }

    #[test]
    fn requests_go_one_after_the_other() {
        let mut job = Job::default();
        assert_eq!(job.start(vec![command("a"), command("b")]), Some(command("a")));
        assert_eq!(job.answer(&command("b"), None), None);
        assert_eq!(job.answer(&command("a"), None), Some(command("b")));
        assert!(job.is_active() && job.take_result().is_none());
        assert_eq!(job.answer(&command("b"), None), None);
        assert!(!job.is_active());
        assert_eq!(job.take_result(), Some(Ok(())));
        assert_eq!(job.take_result(), None);
    }

    #[test]
    fn an_error_ends_the_job() {
        let mut job = Job::default();
        job.start(vec![command("a"), command("b")]);
        assert_eq!(job.answer(&command("a"), Some("no such file")), None);
        assert_eq!(job.take_result(), Some(Err("no such file".into())));
        assert!(!job.is_active());
    }
}
