// Times what the Mac pushed from the moment it happened there, and splits the relay calls reply-latency.mjs timed per hop (#1325), as orca's relay-bench does: the
// phone's frames joined to those the Mac's tap noted (mac.jsonl) by the Broker's box ids.
//
//   MEASURE_DIR=<folder> node scripts/phone/latency-report.mjs phone-<path>-<label>.json...
//
// The Broker stamps each box as it takes it, so its clock is the one both sides share. How far the
// phone's and the Mac's are from it is taken as NTP does, from the quickest round trip, which holds
// a trip out and back to be equal. A box's stamp comes before the object stores it, so the hop after
// a stamp holds the object's own work.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const dir = process.env.MEASURE_DIR;
const names = process.argv.slice(2);
if (!dir || !names.length) {
  console.error('usage: MEASURE_DIR=<folder> latency-report.mjs phone-<path>-<label>.json...');
  process.exit(2);
}
const mac = readFileSync(join(dir, 'mac.jsonl'), 'utf8')
  .trim()
  .split('\n')
  .map((l) => JSON.parse(l));
const landed = new Map(
  mac.filter((f) => f.mark && (f.kind === 'land' || f.kind === 'board')).map((f) => [f.mark, f.t]),
);
const taken = mac.filter((f) => f.way === 'in' && f.frame === 'msg');
const sent = mac.filter((f) => f.way === 'out' && f.frame === 'send');

/** One relay call's times, when its request and answer are both on the Mac's side too. */
function trip(call, frames) {
  // Match the phone's RPC ID. For older recordings without IDs require an isolated exchange.
  // The tap has only envelope metadata, so exclude multipart transfers and ambiguous hops.
  if (call.mark || call.ms === undefined) return;
  const within = frames.filter(
    (f) =>
      (!call.rpcId || call.rpcId === f.rpcId) &&
      f.t >= call.from &&
      f.t <= call.to &&
      (f.frame === 'send' || f.frame === 'msg'),
  );
  if (within.length !== 2) return;
  const [out, first] = within;
  if (!out.relay || !first.relay || out.way !== 'out' || first.way !== 'in') return;
  const asked = taken.find((f) => f.id === first.id - 1);
  if (!asked || asked.size !== out.size) return;
  const back = sent.find((f) => f.t > asked.t);
  if (!back || back.size !== first.size) return;
  return {
    phoneSent: out.t,
    brokerTook: Date.parse(asked.at),
    macGot: asked.t,
    macSent: back.t,
    brokerBack: Date.parse(first.at),
    phoneGot: first.t,
  };
}
const quickest = (trips, round, off) => off(trips.toSorted((a, b) => round(a) - round(b))[0]);
const median = (list) => list.toSorted((a, b) => a - b)[Math.floor(list.length / 2)];

for (const name of names) {
  const { results, frames } = JSON.parse(readFileSync(join(dir, name), 'utf8'));
  const calls = Object.entries(results).map(([call, times]) => [
    call,
    (call === 'after a dead socket' ? [] : times)
      .filter((each) => !each.error)
      .flatMap((each) => trip(each, frames) ?? []),
  ]);
  const all = calls.flatMap(([, trips]) => trips);
  const ahead = (round, off) => (all.length ? quickest(all, round, off) : 0);
  const phoneAhead = ahead(
    (t) => t.brokerTook - t.phoneSent + t.phoneGot - t.brokerBack,
    (t) => (t.phoneSent - t.brokerTook + t.phoneGot - t.brokerBack) / 2,
  );
  const macAhead = ahead(
    (t) => t.macGot - t.brokerTook + t.brokerBack - t.macSent,
    (t) => (t.macGot - t.brokerTook + t.macSent - t.brokerBack) / 2,
  );
  console.log(`\n${name}\n`);
  for (const [what, times] of Object.entries(results)) {
    if (what === 'after a dead socket') {
      const fault = mac.find(
        (f) => f.kind === 'dead' && f.sockets > 0 && f.mark && f.mark === times[0]?.mark,
      );
      const success = times.find((each) => !each.error);
      console.log(
        !fault
          ? 'Unverified dead socket, no matching interruption in the tap log'
          : success
            ? `First success after ${Math.round(success.to - times[0].from)} ms of retries`
            : 'No successful retry',
      );
      continue;
    }
    const pushed = times.filter((each) => landed.has(each.mark) && !each.error);
    if (!pushed.length) continue;
    // With no relay call to set the clocks by, both sides are held to be one computer.
    const took = pushed.map((each) => each.to - phoneAhead - (landed.get(each.mark) - macAhead));
    const [mid, max] = [median(took), Math.max(...took)].map(Math.round);
    console.log(
      `${what}, from the change on the Mac: n ${took.length}, median ${mid} ms, max ${max} ms`,
    );
  }
  if (!all.length) continue;
  console.log();
  console.log(
    '| Call | n | Phone to Broker | Broker to Mac | The Mac | Mac to Broker | Broker to phone |',
  );
  console.log('| --- | --- | --- | --- | --- | --- | --- |');
  for (const [call, trips] of calls) {
    if (!trips.length) continue;
    const hops = [
      (t) => t.brokerTook - t.phoneSent + phoneAhead,
      (t) => t.macGot - t.brokerTook - macAhead,
      (t) => t.macSent - t.macGot,
      (t) => t.brokerBack - t.macSent + macAhead,
      (t) => t.phoneGot - t.brokerBack - phoneAhead,
    ].map((hop) => Math.round(median(trips.map(hop))));
    console.log(`| ${[call, trips.length, ...hops].join(' | ')} |`);
  }
}
