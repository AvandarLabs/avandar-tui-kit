#!/usr/bin/env node
// Decides whether a commit may be published. A published version is
// permanent, so the answer is no unless every fact says yes.
//
// Everything it needs arrives as arguments or on stdin, and it changes
// nothing, so each case can be tested without a repository or a network.

import { readFileSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const RELEASE_BRANCH_PREFIX = 'release-plz-';
const RELEASE_AUTHOR = 'github-actions[bot]';
const DEFAULT_BRANCH = 'main';

const USAGE = `Usage:
  release_decision.mjs --enabled <value> --ci-event <event> --ci-branch <branch>
    --ci-conclusion <conclusion> --commit <sha> --repository <owner/name>
    --parents <count> --commit-tree <sha> --branch-tree <sha>
    --is-tagged <true|false> --pulls <file|->

Prints {"shouldPublish":true|false,"reason":"..."} on stdout and exits 0.
Exits 2 when an argument is missing or unknown.

  --enabled        the repository variable RELEASES_ENABLED; only "true" is yes
  --ci-event       what started the CI run: only "push" can publish
  --ci-branch      the branch CI ran on
  --ci-conclusion  how CI ended on exactly this commit
  --commit         the commit CI ran on
  --parents        how many parents that commit has
  --commit-tree    the tree of that commit
  --branch-tree    the tree of the release branch's last commit, or "none"
  --is-tagged      whether the tag for the version in that commit exists
  --pulls          GitHub's answer for the pull requests behind the commit
`;

const OPTIONS = Object.freeze({
  '--enabled': 'enabled',
  '--ci-event': 'ciEvent',
  '--ci-branch': 'ciBranch',
  '--ci-conclusion': 'ciConclusion',
  '--commit': 'commit',
  '--repository': 'repository',
  '--parents': 'parents',
  '--commit-tree': 'commitTree',
  '--branch-tree': 'branchTree',
  '--is-tagged': 'isTagged',
  '--pulls': 'pulls',
});

function _createRefusal(reason) {
  return { shouldPublish: false, reason };
}

function _isReleasePullRequest(pull, repository) {
  return (
    pull.head?.ref?.startsWith(RELEASE_BRANCH_PREFIX) === true &&
    pull.head?.repo?.full_name === repository &&
    pull.base?.ref === DEFAULT_BRANCH &&
    pull.user?.login === RELEASE_AUTHOR
  );
}

/** Says why the CI run behind `facts` can publish nothing, if it cannot. */
function _findRunRefusal(facts) {
  if (facts.enabled !== 'true') {
    return 'releases are turned off';
  }
  if (facts.ciEvent !== 'push' || facts.ciBranch !== DEFAULT_BRANCH) {
    return `CI did not run for a push to ${DEFAULT_BRANCH}`;
  }
  if (facts.ciConclusion !== 'success') {
    return 'CI did not succeed on this commit';
  }
  return undefined;
}

/** Says why the merged files must not be published, if they must not. */
function _findContentRefusal(facts) {
  // After a merge with a merge commit release-plz publishes the branch's last
  // commit and not the one CI ran on. That is safe only with the same files.
  const isSquashed = facts.parents === '1';
  if (!isSquashed && (facts.commitTree === '' || facts.commitTree !== facts.branchTree)) {
    return 'the merge commit and the release branch hold different files';
  }
  // release-plz skips a crate whose tag exists and publishes the others, which
  // would leave half a release behind.
  if (facts.isTagged !== 'false') {
    return 'the version in this commit has a tag already';
  }
  return undefined;
}

/**
 * Says whether the commit in `facts` may be published, and why. `main` calls
 * it to answer the release workflow's script.
 */
export function decideRelease(facts) {
  const runRefusal = _findRunRefusal(facts);
  if (runRefusal) {
    return _createRefusal(runRefusal);
  }

  const releasePulls = facts.pulls.filter((pull) =>
    _isReleasePullRequest(pull, facts.repository),
  );
  if (releasePulls.length === 0) {
    return _createRefusal('no release pull request is behind this commit');
  }

  // Any second pull request is refused, not only a second release. release-plz
  // picks one by its branch prefix, decide-release.sh takes the branch's tree
  // from one, and with two neither has to be the one checked here.
  if (facts.pulls.length > 1) {
    return _createRefusal('more than one pull request is behind this commit');
  }

  const mergedPull = releasePulls.find(
    (pull) => pull.merged_at && pull.merge_commit_sha === facts.commit,
  );
  if (!mergedPull) {
    return _createRefusal('the commit is not the merge commit of the release pull request');
  }

  const contentRefusal = _findContentRefusal(facts);
  if (contentRefusal) {
    return _createRefusal(contentRefusal);
  }
  return { shouldPublish: true, reason: `release pull request #${mergedPull.number} was merged` };
}

/**
 * Reads the command line into the facts `main` hands to `decideRelease`.
 * Throws an `Error` that names what is wrong.
 */
export function parseArguments(argv) {
  const pairCount = Math.ceil(argv.length / 2);
  const entries = Array.from({ length: pairCount }, (_, pairIndex) => {
    const [flag, value] = argv.slice(pairIndex * 2, pairIndex * 2 + 2);
    const factName = OPTIONS[flag];
    if (!factName) {
      throw new Error(`unknown argument '${flag}'`);
    }
    if (value === undefined) {
      throw new Error(`'${flag}' needs a value`);
    }
    return [factName, value];
  });
  const facts = Object.fromEntries(entries);
  const missingOptions = Object.keys(OPTIONS).filter(
    (option) => facts[OPTIONS[option]] === undefined,
  );
  if (missingOptions.length > 0) {
    throw new Error(`missing ${missingOptions.join(', ')}`);
  }
  return facts;
}

function _readPulls(source) {
  const pulls = JSON.parse(readFileSync(source === '-' ? 0 : source, 'utf8'));
  if (!Array.isArray(pulls)) {
    throw new Error('--pulls is not a list of pull requests');
  }
  return pulls;
}

function main(argv) {
  if (argv.includes('--help') || argv.includes('-h')) {
    process.stdout.write(USAGE);
    return 0;
  }
  try {
    const facts = parseArguments(argv);
    const decision = decideRelease({ ...facts, pulls: _readPulls(facts.pulls) });
    process.stdout.write(`${JSON.stringify(decision)}\n`);
    return 0;
  } catch (error) {
    process.stderr.write(`release_decision.mjs: ${error.message}\n\n${USAGE}`);
    return 2;
  }
}

/** Whether Node was started with this file, also through a symbolic link. */
function _isEntryPoint() {
  const startedPath = process.argv[1];
  if (!startedPath) {
    return false;
  }
  return realpathSync(startedPath) === realpathSync(fileURLToPath(import.meta.url));
}

if (_isEntryPoint()) {
  process.exitCode = main(process.argv.slice(2));
}
