export const ANTHROPIC_CLAUDE_PROVIDER_ID = "anthropic_claude";
export const DEFAULT_ANTHROPIC_MODEL_ID = "claude-haiku-4-5-20251001";

export const SENDABLE_ANTHROPIC_MODELS = [
  {
    id: DEFAULT_ANTHROPIC_MODEL_ID,
    name: "Claude Haiku 4.5",
    role: "固定Snapshot・低コスト優先",
  },
] as const;

export function isSendableAnthropicModel(modelId: string) {
  return SENDABLE_ANTHROPIC_MODELS.some((model) => model.id === modelId);
}
