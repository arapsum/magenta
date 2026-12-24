use serde::{Deserialize, Serialize};

use super::{
    FindingReply, LineRange, ReviewFinding, RoomError, SharedDiff, valid_label, valid_text,
};

const MAX_DIFFS: usize = 64;
const MAX_DIFF_VERSIONS: usize = 512;
const MAX_FINDINGS: usize = 256;
const MAX_REPLIES: usize = 32;
const MAX_RANGE_LINES: usize = 128;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reviews {
    pub(super) diffs: Vec<SharedDiff>,
    pub(super) findings: Vec<ReviewFinding>,
    versions: Vec<Publication>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Publication {
    task_id: String,
    path: String,
    version: String,
}

impl Reviews {
    pub(super) fn diff(&self, task_id: &str, path: &str) -> Option<&SharedDiff> {
        self.diffs
            .iter()
            .find(|item| item.task_id == task_id && item.path == path)
    }

    pub(super) fn publish(
        &mut self,
        diff: SharedDiff,
        expected_version: Option<&str>,
    ) -> Result<(), RoomError> {
        if !valid_relative_path(&diff.path)
            || !valid_label(&diff.version, 128)
            || diff.text.len() > 128 * 1024
            || diff.text.contains('\0')
            || diff.text.lines().count() > 4096
        {
            return Err(RoomError::Invalid);
        }
        let index = self
            .diffs
            .iter()
            .position(|current| current.task_id == diff.task_id && current.path == diff.path);
        let current = index.map(|index| &self.diffs[index]);
        if expected_version != current.map(|current| current.version.as_str())
            || self.versions.iter().any(|seen| {
                seen.task_id == diff.task_id
                    && seen.path == diff.path
                    && seen.version == diff.version
            })
        {
            return Err(RoomError::Conflict);
        }
        if self.versions.len() >= MAX_DIFF_VERSIONS
            || (index.is_none() && self.diffs.len() >= MAX_DIFFS)
        {
            return Err(RoomError::Limit);
        }

        if let Some(index) = index {
            let previous = &self.diffs[index];
            let old_lines: Vec<_> = previous.text.lines().collect();
            let new_lines: Vec<_> = diff.text.lines().collect();
            for finding in self.findings.iter_mut().filter(|finding| {
                !finding.outdated && finding.task_id == diff.task_id && finding.path == diff.path
            }) {
                let next_range = if previous.text == diff.text {
                    Some(finding.range)
                } else {
                    move_range(&old_lines, &new_lines, finding.range)
                };
                if let Some(next_range) = next_range {
                    finding.range = next_range;
                    finding.version.clone_from(&diff.version);
                } else {
                    finding.outdated = true;
                }
            }
        }
        self.versions.push(Publication {
            task_id: diff.task_id.clone(),
            path: diff.path.clone(),
            version: diff.version.clone(),
        });
        if let Some(index) = index {
            self.diffs[index] = diff;
        } else {
            self.diffs.push(diff);
        }
        Ok(())
    }

    pub(super) fn add(&mut self, finding: ReviewFinding) -> Result<(), RoomError> {
        if self.findings.len() >= MAX_FINDINGS {
            return Err(RoomError::Limit);
        }
        if !valid_text(&finding.text, 8192) {
            return Err(RoomError::Invalid);
        }
        self.check_range(
            &finding.task_id,
            &finding.path,
            &finding.version,
            Some(finding.range),
        )?;
        self.findings.push(finding);
        Ok(())
    }

    pub(super) fn resolve(&mut self, id: u64, resolved: bool) -> Result<(), RoomError> {
        self.finding_mut(id)?.resolved = resolved;
        Ok(())
    }

    pub(super) fn reply(&mut self, id: u64, reply: FindingReply) -> Result<(), RoomError> {
        if !valid_text(&reply.text, 8192) {
            return Err(RoomError::Invalid);
        }
        let finding = self.finding_mut(id)?;
        if finding.replies.len() >= MAX_REPLIES {
            return Err(RoomError::Limit);
        }
        finding.replies.push(reply);
        Ok(())
    }

    fn finding_mut(&mut self, id: u64) -> Result<&mut ReviewFinding, RoomError> {
        self.findings
            .iter_mut()
            .find(|finding| finding.id == id)
            .ok_or(RoomError::Conflict)
    }

    pub(super) fn check_range(
        &self,
        task_id: &str,
        path: &str,
        version: &str,
        range: Option<LineRange>,
    ) -> Result<(), RoomError> {
        let diff = self.diff(task_id, path).ok_or(RoomError::Conflict)?;
        if version != diff.version {
            return Err(RoomError::Conflict);
        }
        if let Some(range) = range {
            let lines: Vec<_> = diff.text.lines().collect();
            if range_lines(&lines, range).is_none() {
                return Err(RoomError::Invalid);
            }
        }
        Ok(())
    }
}

fn valid_relative_path(path: &str) -> bool {
    valid_label(path, 512)
        && !path.contains(['\\', ':'])
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

fn range_lines<'a, 'b>(lines: &'a [&'b str], range: LineRange) -> Option<&'a [&'b str]> {
    let start = usize::try_from(range.start.checked_sub(1)?).ok()?;
    let end = usize::try_from(range.end).ok()?;
    if !(1..=MAX_RANGE_LINES).contains(&end.checked_sub(start)?) {
        return None;
    }
    lines.get(start..end)
}

fn move_range(old: &[&str], new: &[&str], range: LineRange) -> Option<LineRange> {
    let anchor = range_lines(old, range)?;
    let mut matches = new
        .windows(anchor.len())
        .enumerate()
        .filter(|(_, lines)| *lines == anchor);
    let (index, _) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(LineRange {
        start: u32::try_from(index + 1).ok()?,
        end: u32::try_from(index + anchor.len()).ok()?,
    })
}
