//! A child in a job object of its own.

use std::{
    io,
    process::{Command, ExitStatus},
};

use process_wrap::std::{ChildWrapper, CommandWrap, CreationFlags, JobObject, KillOnDrop};

use super::{Group, Left, ListEvidence, Look, SignalOutcome, Started};

/// `CREATE_NO_WINDOW`: a child of a terminal app opens no console window.
const NO_WINDOW: CreationFlags = CreationFlags(0x0800_0000);

/// Starts `command` suspended, puts it into a new job, and only then lets it
/// run, so nothing it starts can miss the job.
///
/// The job ends with everything in it when its last handle closes, which also
/// happens when the app itself is killed.
pub fn start(command: Command) -> io::Result<Started> {
    let mut command = CommandWrap::from(command);
    let mut child = command
        .wrap(NO_WINDOW)
        .wrap(JobObject)
        .wrap(KillOnDrop)
        .spawn()?;
    let (stdin, stdout, stderr) = (
        child.stdin().take(),
        child.stdout().take(),
        child.stderr().take(),
    );
    let id = child.id();
    Ok(Started::new(
        Box::new(JobGroup { child }),
        id,
        stdin,
        stdout,
        stderr,
    ))
}

/// Dropping this ends the job and waits until it is empty, so it is dropped
/// only once it is.
struct JobGroup {
    child: Box<dyn ChildWrapper>,
}

impl Group for JobGroup {
    /// Asks below the job. The wrapper around it reports the end of the child
    /// only once the whole job is empty, and would hide a grandchild that
    /// holds a stream.
    fn look(&mut self) -> Look {
        // The guard that ends the job, then the job, then the child.
        let child = self.child.inner_mut().inner_mut();
        match child.try_wait() {
            Ok(None) => Look::Alive,
            Ok(Some(status)) => Look::Ended(status),
            Err(error) => Look::Unknown(error),
        }
    }

    fn end(&mut self) -> SignalOutcome {
        drop(self.child.start_kill());
        SignalOutcome::Ineligible
    }

    fn has_reached_somebody(&self) -> bool {
        false
    }

    /// The wrapper around the job gives a status once the child has ended and
    /// the job is empty.
    fn who_is_left(&mut self) -> Left {
        match self.child.try_wait() {
            Ok(Some(_)) => Left::Nobody,
            Ok(None) => Left::Somebody,
            Err(_) => Left::Unclear(ListEvidence::Inconsistent),
        }
    }

    /// The job counts its processes itself.
    fn num_looks_needed(&self) -> u32 {
        1
    }

    fn collect(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().ok().flatten()
    }
}
