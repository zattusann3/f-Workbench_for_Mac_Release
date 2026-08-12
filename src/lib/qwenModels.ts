export const ALIBABA_MODEL_STUDIO_PROVIDER_ID = "alibaba_model_studio";
export const DEFAULT_QWEN_MODEL_ID = "qwen3.7-plus";

export const SENDABLE_QWEN_MODELS = [
  {
    id: DEFAULT_QWEN_MODEL_ID,
    name: "Qwen 3.7 Plus",
    role: "東京リージョン・料金はConsoleで確認",
  },
] as const;

export function isSendableQwenModel(modelId: string) {
  return SENDABLE_QWEN_MODELS.some((model) => model.id === modelId);
}
