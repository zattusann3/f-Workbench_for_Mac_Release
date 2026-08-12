export const DEFAULT_OPENAI_MODEL_ID = "gpt-5.6-luna";

export const SENDABLE_OPENAI_MODELS = [
  { id: DEFAULT_OPENAI_MODEL_ID, name: "GPT-5.6 Luna", role: "コスト優先" },
  { id: "gpt-5.6-terra", name: "GPT-5.6 Terra", role: "品質とコストの中間" },
  { id: "gpt-5.6-sol", name: "GPT-5.6 Sol", role: "高品質・高コスト" },
] as const;

export function isSendableOpenAiModel(modelId: string) {
  return SENDABLE_OPENAI_MODELS.some((model) => model.id === modelId);
}
