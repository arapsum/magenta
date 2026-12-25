"""Deterministic UI fixture. No credentials, network, commands or edits."""
import json
import os
import sys


def send(**fields):
    print(json.dumps(dict(jsonrpc="2.0", **fields)), flush=True)


def read():
    return json.loads(input())


def result(request, **fields):
    send(id=request["id"], result=fields)


def update(kind, **fields):
    send(method="session/update",
         params=dict(sessionId="fixture", update=dict(sessionUpdate=kind, **fields)))


def message(text):
    update("agent_message_chunk", content=dict(type="text", text=text))


if os.path.isfile(".simulate-startup-failure"):
    sys.exit(1)
if sys.stdin.isatty():
    print("\033[1;35mTest agent\033[0m  •  Ready")
    for line in sys.stdin:
        print("Received " + line.strip().replace("\x1b", "<Escape>"))
else:
    result(read(), protocolVersion=1, agentCapabilities=dict(loadSession=True))
    result(read(), sessionId="fixture", configOptions=[
        dict(type="select", id="model", name="Model", currentValue="local",
             options=[dict(name="Local", value="local")]),
        dict(type="select", id="effort", name="Effort", currentValue="high",
             options=[dict(name="High", value="high")])])
    while True:
        prompt = read()
        if prompt.get("method") != "session/prompt":
            break
        if prompt["params"]["prompt"][0].get("text") == "Choose the review target.":
            send(id="target", method="session/elicitation/create", params=dict(
                sessionId="fixture", mode="form", message="Review target",
                requestedSchema=dict(type="object", properties=dict(
                    target=dict(type="string", enum=["local", "remote"])))))
            response = read()["result"]
            message(response.get("content", {}).get("target", "Declined"))
            result(prompt, stopReason="end_turn")
            continue
        message("I found **one change** in `src/server.ts`. I can run the focused test.")
        update("tool_call", toolCallId="read", title="Read src/server.ts", status="completed")
        send(id="check", method="session/request_permission", params=dict(
            sessionId="fixture", toolCall=dict(toolCallId="test", title="Run endpoint test",
            rawInput=dict(command="npm test -- health")),
            options=[dict(kind="allow_once", optionId="one"),
                     dict(kind="reject_once", optionId="deny")]))
        action = read()["result"]["outcome"].get("optionId")
        message("Approved." if action == "one" else "Skipped the test.")
        result(prompt, stopReason="end_turn")
