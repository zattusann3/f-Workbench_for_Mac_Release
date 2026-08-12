export const DEFAULT_XAI_MODEL_ID = "grok-4.3";

export const SENDABLE_XAI_MODELS = [
  { id: DEFAULT_XAI_MODEL_ID, name: "Grok 4.3", role: "xAI初期検証" },
] as const;

export function isSendableXaiModel(modelId: string) {
  return SENDABLE_XAI_MODELS.some((model) => model.id === modelId);
}
