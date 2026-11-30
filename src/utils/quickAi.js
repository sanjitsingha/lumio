/** How a question starts, in English and in the Hindi people type in Latin letters. */
const QUESTION = /^(who|whom|whose|what|whats|what's|when|where|which|why|how|explain|define|describe|compare|meaning of|difference between|tell me|is|are|was|were|do|does|did|can|could|should|would|will|kya|kaun|kaise|kyun|kyu|kab|kahan|kitna|kitne)\b/i;
const INSTRUCTION = /^(write|translate|summari[sz]e|suggest|list|give me)\b/i;
/** "what is" is not a question yet. */
const MIN_WORDS = 3;

/**
 * Whether Quick AI is offered for a search: one that Enter takes to the web
 * (nothing on this computer comes first), or one that reads as a question.
 * Never when Lummo answers it itself (a sum, a conversion, a time).
 */
export function offersAi(query, { top = null, answered = false, noResults = false } = {}) {
  const text = query.trim();
  if (!text || answered) return false;
  if (noResults || top?.kind === "web") return true;
  const words = text.split(/\s+/).length;
  return words >= MIN_WORDS && (text.endsWith("?") || QUESTION.test(text) || INSTRUCTION.test(text));
}
