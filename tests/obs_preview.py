"""Simulate the OBS v5 handshake and scene API. Requires Python websockets >= 13."""
import asyncio
import json
import os
import secrets
import tempfile
import urllib.error
import urllib.request
from pathlib import Path
from websockets.asyncio.server import serve

root = Path(__file__).resolve().parents[1]
owner, viewer = secrets.token_hex(24), secrets.token_hex(24)
program = "IRL Live"


async def obs(ws):
    global program
    await ws.send(json.dumps({"op": 0, "d": {"rpcVersion": 1}}))
    assert json.loads(await ws.recv())["op"] == 1
    await ws.send(json.dumps({"op": 2, "d": {"negotiatedRpcVersion": 1}}))
    req = json.loads(await ws.recv())["d"]
    method = req["requestType"]
    data = {}
    if method == "GetSourceScreenshot":
        assert req["requestData"]["sourceName"] == "Pause"
        data["imageData"] = "data:image/jpeg;base64,/9j/2Q=="
    elif method == "SetCurrentProgramScene":
        program = req["requestData"]["sceneName"]
    else:
        assert method == "GetCurrentProgramScene"
        data["currentProgramSceneName"] = program
    await ws.send(json.dumps({"op": 7, "d": {"requestId": req["requestId"],
                  "requestStatus": {"result": True}, "responseData": data}}))


def call(path, role=owner, name="Pause"):
    req = urllib.request.Request("http://127.0.0.1:8787/api/" + path,
        headers={"Authorization": "Bearer " + role, "Content-Type": "application/json"},
        data=json.dumps({"name": name, "generation": 0}).encode())
    try:
        with urllib.request.urlopen(req, timeout=5) as res:
            return res.status, res.read()
    except urllib.error.HTTPError as error:
        return error.code, b""


async def run():
    with tempfile.TemporaryDirectory() as work:
        async with serve(obs, "127.0.0.1", 0) as mock:
            cfg = json.loads((root / "config.example.json").read_text())
            cfg.update(simulation=False, obs_port=mock.sockets[0].getsockname()[1])
            Path(work, "config.json").write_text(json.dumps(cfg))
            exe = root / "target/debug" / ("uestreamhub.exe" if os.name == "nt" else "uestreamhub")
            env = {k: v for k, v in os.environ.items() if not k.startswith(("TWITCH_", "YT_", "HUB_"))}
            p = await asyncio.create_subprocess_exec(exe, cwd=work, stdout=asyncio.subprocess.PIPE,
                  env={**env, "HUB_OWNER": owner, "HUB_VIEWER": viewer})
            try:
                assert b"8787" in await asyncio.wait_for(p.stdout.readline(), 15)
                assert (await asyncio.to_thread(call, "scene-preview", viewer))[0] == 403
                assert (await asyncio.to_thread(call, "scene-preview", owner, "Unknown"))[0] == 403
                assert await asyncio.to_thread(call, "scene-preview") == (200, bytes.fromhex("ffd8ffd9"))
                assert program == "IRL Live"
                assert (await asyncio.to_thread(call, "control/lock"))[0] == 200
                assert (await asyncio.to_thread(call, "control/scene"))[0] == 409
                assert program == "IRL Live"
                assert (await asyncio.to_thread(call, "control/unlock"))[0] == 200
                assert (await asyncio.to_thread(call, "control/scene"))[0] == 200
                assert program == "Pause"
                assert (await asyncio.to_thread(call, "control/privacy"))[0] == 200
                assert (await asyncio.to_thread(call, "scene-preview"))[0] == 409
                print("OBS preview, TAKE, access, lock and privacy passed")
            finally:
                if p.returncode is None:
                    p.terminate()
                await p.wait()


if __name__ == "__main__":
    asyncio.run(run())
