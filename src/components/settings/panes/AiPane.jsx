import { useState } from "react";
import { CircleAlert } from "lucide-react";
import { Button, Group, Input, LinkRow, Row, Select, StatusDot, ToggleRow } from "../../common/controls";
import { PaneHeader } from "../PaneHeader";
import { useSettings, useUpdateSettings } from "../../../hooks/useSettings";
import { api, errorMessage } from "../../../services/tauri";
import { toast } from "../../../stores/toastStore";
import { AI_PROVIDERS, aiName, MAX_AI_CONNECTIONS } from "../../../utils/aiProviders";

function Problem({ children }) {
  return (
    <div className="flex items-start gap-2 px-3.5 py-2.5 text-[12px] leading-[16px] text-danger" role="alert">
      <CircleAlert size={14} className="mt-[1px] shrink-0" aria-hidden />
      <span className="min-w-0 break-words">{children}</span>
    </div>
  );
}

/** Adds one of the `free` providers: paste its key and test it. A key that works is kept. */
function Connect({ free, first }) {
  const [chosen, setChosen] = useState(null);
  // once added, a provider is no longer offered
  const provider = free.some((p) => p.value === chosen) ? chosen : free[0].value;
  const [key, setKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState(null);

  const connect = async () => {
    if (busy || !key.trim()) return;
    setBusy(true);
    setProblem(null);
    try {
      await api.connectAi(provider, key);
      setKey("");
      toast.success(`${aiName(provider)} is added`);
    } catch (e) {
      setProblem(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <Group title={first ? "Connect" : "Add another"}>
        <Row label="Provider" description={AI_PROVIDERS.find((p) => p.value === provider)?.good}>
          <Select
            label="Provider"
            value={provider}
            options={free}
            locked={busy}
            onChange={(next) => {
              setChosen(next);
              setProblem(null);
            }}
          />
        </Row>
        <LinkRow label={`Get a free ${aiName(provider)} key`} onClick={() => api.openAiKeyPage(provider).catch((e) => toast.error(errorMessage(e)))} />
        <form
          onSubmit={(e) => {
            e.preventDefault();
            connect();
          }}
        >
          <Row label="API key">
            <Input
              label="API key"
              type="password"
              value={key}
              disabled={busy}
              width={250}
              placeholder={`Paste your ${aiName(provider)} key`}
              onChange={(next) => {
                setKey(next);
                setProblem(null);
              }}
            />
          </Row>
        </form>
        {problem && <Problem>{problem}</Problem>}
        <Row label={busy ? `Testing the key with ${aiName(provider)}…` : "A key that works is added"}>
          <Button variant="primary" busy={busy} disabled={!key.trim()} onClick={connect}>
            Test connection
          </Button>
        </Row>
      </Group>
    </>
  );
}

function Connection({ provider }) {
  const [busy, setBusy] = useState(null);
  const [problem, setProblem] = useState(null);
  const name = aiName(provider);

  const run = async (what, work, done) => {
    setBusy(what);
    setProblem(null);
    try {
      await work(provider);
      if (done) toast.success(done);
    } catch (e) {
      setProblem(errorMessage(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <>
      <Row
        label={
          <span className="flex items-center gap-2">
            <StatusDot tone={problem ? "error" : "ok"} />
            {name}
          </span>
        }
      >
        <Button busy={busy === "test"} disabled={busy !== null} onClick={() => run("test", api.testAi, `${name} is working`)}>
          Test
        </Button>
        <Button variant="destructive" busy={busy === "remove"} disabled={busy !== null} onClick={() => run("remove", api.disconnectAi)}>
          Remove
        </Button>
      </Row>
      {problem && <Problem>{problem}</Problem>}
    </>
  );
}

function Note({ children }) {
  return <p className="mb-2 px-1 text-[11.5px] leading-[16px] text-secondary">{children}</p>;
}

export default function AiPane() {
  const { connections, wikipedia, webSearch } = useSettings().ai;
  const update = useUpdateSettings();
  const set = (patch) => update({ ai: patch });
  const added = new Set(connections.map((c) => c.provider));
  const free = AI_PROVIDERS.filter((p) => !added.has(p.value));
  const several = connections.length > 1;
  return (
    <>
      <PaneHeader pane="ai" />
      {connections.length > 0 && (
        <Group title={`Connected (${connections.length} of ${MAX_AI_CONNECTIONS})`}>
          {connections.map((connection) => (
            <Connection key={connection.provider} provider={connection.provider} />
          ))}
        </Group>
      )}
      {free.length > 0 && connections.length < MAX_AI_CONNECTIONS && <Connect free={free} first={connections.length === 0} />}
      {connections.length > 0 && (
        <Group title="Answers">
          <ToggleRow
            label="Wikipedia"
            description="Shows a picture and checks facts for people, places and things"
            checked={wikipedia}
            onChange={(v) => set({ wikipedia: v })}
          />
          <ToggleRow
            label="Web search"
            description={
              added.has("groq")
                ? "Groq searches the web for news, prices and scores, where your key allows it. A paid Groq account may be charged."
                : "Needs Groq"
            }
            checked={webSearch && added.has("groq")}
            disabled={!added.has("groq")}
            onChange={(v) => set({ webSearch: v })}
          />
        </Group>
      )}
      {connections.length === 1 && <Note>Add more and they work as one: when one is busy or slow, another answers.</Note>}
      {several && (
        <Note>
          They work as one. Each question goes to the AI that suits it and is fast right now; if that one is busy, at its limit or
          slow, the next one answers.
        </Note>
      )}
      {connections.length > 0 && (
        <Note>
          Type a question in Spotlight and press Tab. Only then is it sent, to {several ? "one of these, or two when the first is slow" : aiName(connections[0].provider)},
          under their own terms{added.has("gemini") && "; Google may use questions from free keys to improve its products"}.{wikipedia && " Its topic is also looked up on Wikipedia."}
        </Note>
      )}
      <Note>Lummo picks models that your keys can use. Keys are kept in your system’s password store, not in Lummo’s settings.</Note>
    </>
  );
}
