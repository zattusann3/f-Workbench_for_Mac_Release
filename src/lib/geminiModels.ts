export const GOOGLE_GEMINI_PROVIDER_ID = "google_gemini";
export const DEFAULT_GEMINI_MODEL_ID = "gemini-3.6-flash";

export const SENDABLE_GEMINI_MODELS = [
  {
    id: DEFAULT_GEMINI_MODEL_ID,
    name: "Gemini 3.6 Flash",
    role: "Stable・速度と知能のバランス",
  },
] as const;

export function isSendableGeminiModel(modelId: string) {
  return SENDABLE_GEMINI_MODELS.some((model) => model.id === modelId);
}
