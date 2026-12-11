// Container queries on width use only the three steps of the responsive system (2026-12-02): narrow 30rem, medium 45rem,
// wide 60rem (tokens.css lists them; var() is not allowed in @container, so this rule keeps them in one place).
// Height queries are not breakpoints and are left alone.
import stylelint from "stylelint";

const { createPlugin, utils } = stylelint;
export const ruleName = "hana/container-steps";
export const STEPS = ["30rem", "45rem", "60rem"];
const messages = utils.ruleMessages(ruleName, {
  rejected: (v) => `Container width step ${v} is not one of ${STEPS.join(" / ")} (narrow / medium / wide).`,
});

/** Lengths compared with a width feature in a container query's params, e.g. "(max-width: 640px)" → ["640px"]. */
export function widthLengths(params) {
  const out = [];
  const re = /\(\s*(?:(?:min-|max-)?(?:width|inline-size))\s*(?::|[<>]=?)\s*([^)\s]+)\s*\)|\(\s*([^)\s]+)\s*[<>]=?\s*(?:width|inline-size)\s*\)/g;
  for (const m of params.matchAll(re)) out.push(m[1] ?? m[2]);
  return out;
}

const rule = (on) => (root, result) => {
  if (!on) return;
  root.walkAtRules("container", (at) => {
    for (const v of widthLengths(at.params)) {
      if (!STEPS.includes(v)) utils.report({ ruleName, result, node: at, message: messages.rejected(v), word: v });
    }
  });
};
rule.ruleName = ruleName;
rule.messages = messages;
export default createPlugin(ruleName, rule);
