import { useCallback, useState } from "react";
import { Button, Group, Row, Select, ToggleRow, Input } from "../../common/controls";
import { PaneHeader } from "../PaneHeader";
import { useSettings, useUpdateSettings } from "../../../hooks/useSettings";
import { api, errorMessage } from "../../../services/tauri";
import { usePlatform } from "../../../hooks/usePlatform";
import { toast } from "../../../stores/toastStore";

const PROVIDERS = [
  { value: "openai", label: "OpenAI" },
  { value: "anthropic", label: "Anthropic" },
  { value: "google", label: "Google Gemini" },
  { value: "custom", label: "Custom (OpenAI-compatible)" },
];

export default function AiPane() {
  const settings = useSettings();
  const update = useUpdateSettings();
  const [busy, run] = useAction();
  const platform = usePlatform();

  const set = (patch) => update({ ai: patch });

  return (
    <>
      <PaneHeader pane="ai" />
      <Group title="AI Provider">
        <Row label="Provider">
          <Select label="Provider" value={settings.ai.provider || "openai"} options={PROVIDERS} onChange={(v) => set({ provider: v })} />
        </Row>
        <Row label="API Key">
          <Input
            label="API Key"
            type="password"
            value={settings.ai.apiKey || ""}
            onChange={(v) => set({ apiKey: v })}
            placeholder="Enter your API key"
          />
        </Row>
        <Row label="Model">
          <Input
            label="Model"
            value={settings.ai.model || ""}
            onChange={(v) => set({ model: v })}
            placeholder="e.g., gpt-4o, claude-3-5-sonnet-20241022"
          />
        </Row>
      </Group>
      {platform?.os === "windows" && (
        <Group title="BYOK (Bring Your Own Key)">
          <Row label="Encrypted Storage Note">
            <p className="text-[11px] text-muted-foreground mb-1">
              Your API key is encrypted and stored locally. Lummo does not transmit your key to any server.
            </p>
            <p className="text-[11px] text-muted-foreground">
              You can use the key with Lummo's built-in AI features for web search, content generation, and more.
            </p>
          </Row>
        </Group>
      )}
    </>
  );
}

function useAction() {
  const [busy, setBusy] = useState(null);
  const run = useCallback(async (key, fn, success) => {
    setBusy(key);
    try {
      await fn();
      if (success) toast.success(success);
    } catch (e) {
      toast.error(errorMessage(e));
    } finally {
      setBusy(null);
    }
  }, []);
  return [busy, run];
}