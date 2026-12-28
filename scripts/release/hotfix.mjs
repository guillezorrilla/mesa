// A maintenance branch has exactly one squash on its namesake stable. Never accept a
// caller's choice of base, head branch or PR as evidence of what GitHub merged.
import { changeNote } from './notes.mjs';
import { owner as login } from './remote.mjs';

const checks = { verify: 'ci.yml', 'pr-title': 'pr-title.yml' };

function ownerOnly(policy, target, pattern, types) {
  const [admin] = policy.bypass_actors ?? [];
  if (
    policy.target !== target ||
    policy.enforcement !== 'active' ||
    !policy.conditions.ref_name.include.includes(pattern) ||
    policy.conditions.ref_name.exclude.length ||
    policy.bypass_actors?.length !== 1 ||
    admin.actor_type !== 'RepositoryRole' ||
    admin.actor_id !== 5 ||
    admin.bypass_mode !== 'always' ||
    policy.rules.length !== types.length ||
    !types.every((type) => policy.rules.some((r) => r.type === type))
  )
    throw new Error(`${pattern} must be owner-only`);
}

function protections(api, branch, base, sha, owner) {
  const rules = api(`rules/branches/${encodeURIComponent(branch)}`);
  const creation = rules.find((rule) => rule.type === 'creation');
  const reviews = rules.filter((rule) => rule.type === 'pull_request');
  const approvals = Math.max(...reviews.map((r) => r.parameters.required_approving_review_count));
  const review = reviews.find((r) => r.parameters.dismiss_stale_reviews_on_push);
  const required = rules.find(
    (rule) => rule.type === 'required_status_checks' && rule.ruleset_id === review?.ruleset_id,
  )?.parameters;
  if (
    !creation?.ruleset_id ||
    !review?.ruleset_id ||
    creation.ruleset_id === review.ruleset_id ||
    !Number.isInteger(approvals) ||
    approvals < 0 ||
    !['deletion', 'non_fast_forward', 'required_linear_history', 'required_status_checks'].every(
      (type) => rules.some((rule) => rule.type === type && rule.ruleset_id === review.ruleset_id),
    ) ||
    !required?.strict_required_status_checks_policy ||
    !Object.keys(checks).every((name) =>
      required.required_status_checks.some(
        (check) => check.context === name && check.integration_id === 15368,
      ),
    )
  )
    throw new Error(`${branch} lacks required maintenance protections`);

  // Only an administrator can inspect the bypass list and rule suite history. Do
  // this before creating the tag. The read-only workflow repeats the public proof.
  if (!owner) return approvals;
  ownerOnly(api(`rulesets/${creation.ruleset_id}`), 'branch', 'refs/heads/maintenance/*', [
    'creation',
  ]);
  const policy = api(`rulesets/${review.ruleset_id}`);
  if (policy.enforcement !== 'active' || policy.bypass_actors?.length !== 0)
    throw new Error('maintenance rules must not allow bypass');
  const tags = api('rulesets?per_page=100').find(
    (r) => r.target === 'tag' && r.name === 'release tags',
  );
  if (!tags) throw new Error('missing release tag rules');
  ownerOnly(api(`rulesets/${tags.id}`), 'tag', 'refs/tags/v*', ['creation', 'update', 'deletion']);
  const ref = `refs/heads/${branch}`;
  const suites = api(`rulesets/rule-suites?ref=${encodeURIComponent(ref)}&time_period=month`);
  const push = suites.find((s) => s.ref === ref && s.after_sha === sha && s.result !== 'fail');
  if (push?.before_sha !== base || push.result !== 'pass')
    throw new Error('missing or bypassed maintenance merge');
  const suite = api(`rulesets/rule-suites/${push.id}`);
  for (const type of ['pull_request', 'required_status_checks']) {
    if (
      !suite.rule_evaluations.some(
        (rule) =>
          rule.rule_source.id === review.ruleset_id &&
          rule.rule_type === type &&
          rule.enforcement === 'active' &&
          rule.result === 'pass',
      )
    )
      throw new Error(`missing enforcement of ${type}`);
  }
  return approvals;
}

function reviewed(api, pr, approvals) {
  const reviews = api(`pulls/${pr.number}/reviews?per_page=100`);
  const decisions = new Map();
  for (const review of reviews) {
    if (
      review.commit_id === pr.head.sha &&
      review.user.id !== pr.user.id &&
      ['OWNER', 'MEMBER', 'COLLABORATOR'].includes(review.author_association) &&
      Date.parse(review.submitted_at) <= Date.parse(pr.merged_at) &&
      ['APPROVED', 'CHANGES_REQUESTED', 'DISMISSED'].includes(review.state)
    )
      decisions.set(review.user.id, review.state);
  }
  if (
    reviews.length >= 100 ||
    [...decisions.values()].filter((state) => state === 'APPROVED').length < approvals ||
    [...decisions.values()].includes('CHANGES_REQUESTED')
  )
    throw new Error('missing independent approval of the final fix');

  // GitHub can clear pull_requests after merge. An overlapping PR from the
  // same branch can test a different merge tree, even with the same head SHA.
  const source = pr.head.repo.full_name.split('/')[0] + ':' + pr.head.ref;
  const siblings = api(`pulls?state=all&head=${encodeURIComponent(source)}&per_page=100`);
  const unique =
    siblings.length < 100 &&
    siblings.some((p) => p.number === pr.number) &&
    siblings.every(
      (p) =>
        p.number === pr.number ||
        Date.parse(p.closed_at) < Date.parse(pr.created_at) ||
        Date.parse(p.created_at) > Date.parse(pr.merged_at),
    );
  for (const [name, workflow] of Object.entries(checks)) {
    const path = `actions/workflows/${workflow}/runs?event=pull_request&head_sha=${pr.head.sha}`;
    const run = api(path).workflow_runs.find(
      (r) =>
        r.head_branch === pr.head.ref &&
        r.head_repository?.full_name === pr.head.repo.full_name &&
        Date.parse(r.created_at) >= Date.parse(pr.created_at) &&
        Date.parse(r.created_at) <= Date.parse(pr.merged_at) &&
        (r.pull_requests.length
          ? r.pull_requests.length === 1 && r.pull_requests[0].number === pr.number
          : unique),
    );
    if (
      run?.event !== 'pull_request' ||
      run.status !== 'completed' ||
      run.conclusion !== 'success' ||
      run.head_sha !== pr.head.sha ||
      !api(`actions/runs/${run.id}/jobs?per_page=100`).jobs.some(
        (j) =>
          j.name === name &&
          j.conclusion === 'success' &&
          j.head_sha === pr.head.sha &&
          Date.parse(j.completed_at) >= Date.parse(pr.created_at) &&
          Date.parse(j.completed_at) <= Date.parse(pr.merged_at),
      )
    )
      throw new Error(`fix PR needs a successful ${name} check`);
  }
}

function fixFiles(git, base, sha) {
  const files = git('diff', '--no-renames', '--name-only', base, sha).split('\n');
  if (
    git('ls-tree', sha, '--', ...files)
      .split('\n')
      .some((row) => !row.startsWith('100644 '))
  )
    throw new Error('hotfix changes must be regular files');
  const notes = files.filter((path) => /^changes\/[a-z0-9-]+\.md$/.test(path));
  const source = files.filter((path) =>
    /^(apps\/desktop\/(src|src-tauri\/src)|packages\/core\/src|rust\/(crates\/)?[\w-]+\/(src|tests))\/.+\.(rs|tsx?|css)$/.test(
      path,
    ),
  );
  if (notes.length !== 1 || !source.length || source.length + 1 !== files.length)
    throw new Error('expected only desktop, core or CLI source and one fix note');
  const [note] = notes;
  if (
    git('ls-tree', base, '--', note) ||
    changeNote(note, git('show', `${sha}:${note}`)).type !== 'fixed'
  )
    throw new Error('a hotfix must add one new fixed note');
}

export function verifyHotfix({ api, git, stable, base, sha, owner }) {
  const branch = `maintenance/${stable}`;
  if (
    api('releases/latest').tag_name !== stable ||
    git('rev-parse', `refs/tags/${stable}^{commit}`) !== base
  )
    throw new Error('stale stable release or tag');
  if (!git('ls-tree', base, '--', 'scripts/release/hotfix.mjs'))
    throw new Error('stable predates hotfix support, first ship a normal stable from main');
  const ref = api(`git/ref/heads/${branch}`);
  if (
    ref.ref !== `refs/heads/${branch}` ||
    ref.object.type !== 'commit' ||
    ref.object.sha !== sha ||
    git('show', '-s', '--format=%P', sha) !== base
  )
    throw new Error(`expected a single squash on ${stable} at the tip of ${branch}`);
  const approvals = protections(api, branch, base, sha, owner);
  const pulls = api(`pulls?state=closed&base=${encodeURIComponent(branch)}`);
  const merged = pulls.filter(
    (p) => p.merged_at && p.base.ref === branch && p.merge_commit_sha === sha,
  );
  const [pr] = merged;
  if (merged.length !== 1 || !/^fix\([a-z0-9-]+\): .+/.test(pr.title))
    throw new Error(`expected one merged fix PR to ${branch}`);
  const details = api(`pulls/${pr.number}`);
  if (
    details.merged_by?.login !== login ||
    details.merge_commit_sha !== sha ||
    details.head.sha !== pr.head.sha ||
    !git('show', '-s', '--format=%b', sha)
      .split('\n')
      .includes(`Project review passed for ${pr.head.sha}`)
  )
    throw new Error('owner must squash after recording project review of the exact PR head');
  const head = api(`git/commits/${pr.head.sha}`);
  if (
    head.parents.length !== 1 ||
    head.parents[0].sha !== base ||
    head.tree.sha !== git('rev-parse', `${sha}^{tree}`)
  )
    throw new Error('the squash must exactly match one reviewed commit based on stable');
  fixFiles(git, base, sha);
  reviewed(api, pr, approvals);
  return pr.number;
}
