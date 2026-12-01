// Run by test_infrastructure.py against the actual workflow's script with mocks.
import fs from 'node:fs';
import assert from 'node:assert/strict';
const script = JSON.parse(fs.readFileSync(0, 'utf8'));
const AsyncFunction = Object.getPrototypeOf(async function() {}).constructor;
const execute = new AsyncFunction('context', 'github', script);
const cases = [
  { issue: {number: 12, labels: [{name: 'bug'}], title: '$(untrusted text)', body: 'untrusted'}, expected: 1 },
  { issue: {number: 13, labels: [{name: 'status: accepted'}]}, expected: 0 },
  { issue: {number: 14, labels: ['status: needs-triage']}, expected: 0 },
  { issue: {number: 15, labels: [], pull_request: {}}, expected: 0 }
];
for (const item of cases) {
  const calls = [];
  await execute(
    {payload: {issue: item.issue}, repo: {owner: 'fixture-owner', repo: 'fixture-repo'}},
    {rest: {issues: {addLabels: async payload => calls.push(payload)}}}
  );
  assert.equal(calls.length, item.expected);
  if (calls.length) {
    assert.deepEqual(calls[0], {
      owner: 'fixture-owner', repo: 'fixture-repo', issue_number: 12,
      labels: ['status: needs-triage']
    });
  }
}
console.log(JSON.stringify({passed: cases.length, scope: 'mocked GitHub API; no remote mutation'}));
