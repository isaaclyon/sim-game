/** The inspector card's parts that show, one fact per line, as `name: value` for a pair. */
export function cardText(card) {
  const lines = [];
  const text = (el) => el.textContent.trim();
  const part = (id) => [...card.descendants()].find((el) => el.id === `inspector-${id}`);
  for (const id of ['title', 'sub', 'alert']) if (!part(id).hidden) lines.push(text(part(id)));
  for (const row of part('people').children) {
    const name = row.querySelector('strong');
    lines.push(name ? `${text(name)}: ${text(row.querySelector('small'))}` : text(row));
  }
  for (const id of ['trip', 'land'])
    if (!part(id).hidden)
      lines.push(
        ...[...part(id).descendants()]
          .filter((el) => el.localName === 'span' || el.classList.contains('spoiled'))
          .map(text),
        ...[...part(id).querySelectorAll('small')].map(text),
      );
  const facts = part('facts').children;
  for (let i = 0; i < facts.length; i += 2) lines.push(`${text(facts[i])}: ${text(facts[i + 1])}`);
  return lines.filter(Boolean).join('\n');
}
