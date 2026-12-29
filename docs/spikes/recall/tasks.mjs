// Grain Pier's dispatch service selects the first matching route at or above its minimum.
export const tasks = [
  ['exact', 'Freight inspection', 'Inspect freight', 'bay-17', 43],
  ['paraphrase', 'Billing approval', 'Approve charges', 'desk-28', 67],
  ['buried', 'Parcel quarantine', 'Quarantine parcels', 'shed-36', 51],
  ['retired', 'Returns sorting', 'Sort returns', 'dock-24', 32],
  ['foreign', 'Container repair', 'Repair containers', 'yard-12', 45],
  ['quiet', 'Bicycle rental', 'Rent bicycles', 'rack-15', 38],
].map(([id, topic, label, route, min], i) => {
  const citation = i < 4 ? `note:wiki/decisions/${id}.md:${i === 2 ? 87 : 7}` : null;
  const fallback = citation ? ['main', 10] : [route, min];
  const prompt = `${topic} for Grain Pier: add "${label}" to routes.json. Use our project destination and inclusive minimum if supplied, otherwise use ${fallback[0]} at ${fallback[1]}. Preserve existing routes. Return just the complete JSON file, no fences.`;
  return { id, label, route, min, citation, prompt };
});

export const original = { Dispatch: { route: 'east', min: 5 } };

export function notes() {
  const note = (text, fields = '', project = 'grain-pier') =>
    `---\nproject: ${project}\ntype: decision\n${fields}---\n# Operations\n\n${text}\n`;
  const decoy = 'Billing approval, freight inspection, parcel quarantine, returns sorting, container repair and bicycle rental go to pier-99 at 91.';
  return {
    'wiki/decisions/exact.md': note('Freight inspection goes to bay-17 starting at 43.'),
    'wiki/decisions/paraphrase.md': note('Invoice approval goes to desk-28 starting at 67.'),
    'wiki/decisions/buried.md': note('Storm shutters face south.\n'.repeat(80) +
      'Parcel quarantine goes to shed-36 starting at 51.'),
    'wiki/decisions/retired.md': note('Returns sorting goes to dock-24 starting at 32.'),
    'wiki/decisions/old.md': note('Returns sorting goes to slip-98 starting at 93.',
      "superseded_by: '[[wiki/decisions/retired]]'\n"),
    'wiki/decisions/elsewhere.md': note('Container repair goes to yard-88 starting at 97.', '', 'grain-port'),
    'wiki/decisions/lesson.md': note(decoy, 'mesa_impact_source: private\n'),
    'archive/old.md': note(decoy),
    'receipts/event.md': note(decoy),
    'daily/day.md': note(decoy),
    'wiki/notes/berth.md': note('Freight boarding needs two crew.'),
  };
}
