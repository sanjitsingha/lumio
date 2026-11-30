import { useCallback, useState } from "react";
import { api, errorMessage } from "../services/tauri";

/**
 * Hook that provides AI request functionality with stored BYOK settings.
 * @returns {Object} AI hook with send request function and settings state
 */
export function useAI() {
  const [isLoading, setIsLoading] = useState(false);
  const [lastError, setLastError] = useState(null);

  const sendRequest = useCallback(async ({
    provider,
    model,
    systemPrompt,
    userMessage,
  }) => {
    setIsLoading(true);
    setLastError(null);

    try {
      const response = await api.sendAIRequest({
        provider,
        model,
        systemPrompt,
        userMessage,
      });

      return {
        success: true,
        data: response,
        error: null,
      };
    } catch (error) {
      const errMsg = errorMessage(error);
      console.error("AI request failed:", errMsg);
      setLastError(errMsg);
      return {
        success: false,
        data: null,
        error: errMsg,
      };
    } finally {
      setIsLoading(false);
    }
  }, []);

  return {
    sendRequest,
    isLoading,
    lastError,
  };
}

export default useAI;