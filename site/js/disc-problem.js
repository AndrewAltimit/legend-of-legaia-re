/* What a refused file is and what to pick instead. The readers' own error
 * for a wrong disc and for a copy cut short is the same one, naming the
 * archive it missed. */
export function discProblem(why) {
  const other = /This disc is .*$/.exec(why);
  if (other) return other[0];
  return /PROT\.DAT not found in (the )?disc image/.test(why)
    ? 'It is not the Legend of Legaia disc, or the copy is incomplete. Choose the .bin of your own disc copy.'
    : `The copy is damaged or incomplete: copy or dump the disc again. (${why})`;
}
