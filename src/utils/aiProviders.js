/** The AI providers with a free API (`AiProvider` in `ai.rs`), and what each is asked for first. */
export const AI_PROVIDERS = [
  { value: "groq", label: "Groq", good: "Quick answers" },
  { value: "gemini", label: "Google Gemini", good: "Hard questions and languages" },
  { value: "openrouter", label: "OpenRouter", good: "Many free models, when others are busy" },
  { value: "cohere", label: "Cohere", good: "Languages, and a spare when others are busy" },
];
/** `MAX_AI_CONNECTIONS` in `storage/settings.rs`. */
export const MAX_AI_CONNECTIONS = 4;

export const aiName = (provider) => AI_PROVIDERS.find((p) => p.value === provider)?.label ?? provider;
