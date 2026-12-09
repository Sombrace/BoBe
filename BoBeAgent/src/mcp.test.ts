import assert from "node:assert/strict";
import test, { type TestContext } from "node:test";
import { mkdir, readdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import { configuration, configureMcp, fixture, host, mcpChat, mcpFixture, userText } from "./test-support.ts";
import { isRecord } from "./protocol.ts";
import type { WorkerHost } from "./worker.ts";

async function connected(t: TestContext, worker: WorkerHost): Promise<void> {
  let id = 100;
  await t.waitFor(async () => {
    const status = await worker.request({ id: id++, method: "mcp_status", params: {} });
    assert.ok(Array.isArray(status) && status.every(server => isRecord(server) && server.connected), "MCP fixture connects");
  }, { interval: 50, timeout: 15_000 });
}

test("native pi MCP connects, honors exclusions, executes, reloads, and closes its process", async t => {
  const paths = await fixture(t);
  const config = configuration(paths);
  configureMcp(config);
  config.mcp.servers.sample!.env.BOBE_TEST_PAGINATION = "1";
  let count = 0;
  const { worker } = await host(t, config, context => {
    assert.equal(JSON.stringify(context).includes("mcp__sample__hidden"), false);
    return ++count === 1
      ? { tools: [{ id: "mcp-1", name: "mcp__sample__echo", arguments: { text: "echo value" } }] }
      : { text: "MCP completed." };
  });
  await connected(t, worker);
  const tools = await worker.request({ id: 500, method: "mcp_tools", params: { server_name: "sample" } });
  assert.deepEqual(tools, [
    { name: "echo", description: "Controlled echo tool" },
    { name: "wait", description: "Controlled wait tool" },
  ]);
  const pid = Number(await readFile(join(paths.workspace, "mcp.pid"), "utf8"));
  await worker.request({ id: 501, method: "chat", params: mcpChat });
  assert.equal(count, 2);
  await worker.request({ id: 502, method: "reload", params: { mcp: { servers: {} } } });
  assert.deepEqual(await worker.request({ id: 503, method: "mcp_status", params: {} }), []);
  assert.throws(() => process.kill(pid, 0), error => isRecord(error) && error.code === "ESRCH");
});

test("a reload adds MCP servers on the stateless 2026-07-28 revision, including one that exits after rejecting initialize", async t => {
  const paths = await fixture(t);
  const starts = join(paths.root, "stateless-starts");
  await mkdir(starts, { mode: 0o700 });
  const server = (env: Record<string, string>) => ({
    command: process.execPath, args: [mcpFixture], env, timeout_ms: 15_000, excluded_tools: ["hidden"],
  });
  let count = 0;
  const { worker } = await host(t, configuration(paths), () => ++count === 1
    ? { tools: [{ id: "mcp-1", name: "mcp__restarted__echo", arguments: { text: "stateless echo" } }] }
    : { text: "Stateless MCP completed." });
  await worker.request({ id: 2, method: "reload", params: { mcp: { servers: {
    discovered: server({ BOBE_TEST_STATELESS: "discover" }),
    restarted: server({ BOBE_TEST_STATELESS: "exit", BOBE_TEST_START_DIR: starts, BOBE_TEST_START_LIMIT: "8" }),
  } } } });
  assert.deepEqual(await worker.request({ id: 3, method: "mcp_status", params: {} }), [
    { name: "discovered", connected: true, status: "connected", error: null },
    { name: "restarted", connected: true, status: "connected", error: null },
  ]);
  for (const [index, name] of ["discovered", "restarted"].entries()) {
    assert.deepEqual(await worker.request({ id: 4 + index, method: "mcp_tools", params: { server_name: name } }), [
      { name: "echo", description: "Controlled echo tool" },
      { name: "wait", description: "Controlled wait tool" },
    ]);
  }
  assert.equal((await readdir(starts)).length, 4, "each connection restarts once");
  await worker.request({ id: 6, method: "chat", params: mcpChat });
  assert.equal(count, 2);
});

test("an MCP server that refuses initialize and discovery fails the reload with its own error", async t => {
  const paths = await fixture(t);
  const { worker } = await host(t, configuration(paths), () => ({ text: "Still here." }));
  const started = Date.now();
  await assert.rejects(worker.request({ id: 2, method: "reload", params: { mcp: { servers: { broken: {
    command: process.execPath, args: [mcpFixture], env: { BOBE_TEST_INITIALIZE_ERROR: "Broken server" },
    timeout_ms: 15_000, excluded_tools: [],
  } } } } }), /MCP server broken: Broken server/);
  assert.ok(Date.now() - started < 15_000);
  assert.deepEqual(await worker.request({ id: 3, method: "mcp_status", params: {} }), []);
});

test("native MCP in-flight tools settle on abort and owned servers stop at shutdown", async t => {
  const paths = await fixture(t);
  const config = configuration(paths);
  configureMcp(config);
  const toolRequested = Promise.withResolvers<void>();
  const { worker, notifications } = await host(t, config, context => {
    if (userText(context) === "After abort") return { text: "Recovered." };
    toolRequested.resolve();
    return { tools: [{ id: "mcp-wait", name: "mcp__sample__wait", arguments: { text: "never finish" } }] };
  });
  await connected(t, worker);
  const pid = Number(await readFile(join(paths.workspace, "mcp.pid"), "utf8"));
  const pointer = await readFile(join(paths.root, "agent/session.json"), "utf8");
  const running = worker.request({ id: 500, method: "chat", params: mcpChat });
  const rejected = assert.rejects(running);
  await toolRequested.promise;
  await t.waitFor(() => assert.ok(notifications.some(notification => notification.method === "event" &&
    notification.params.delta.type === "tool_start")), { interval: 5, timeout: 5_000 });
  await worker.request({ id: 501, method: "abort", params: { request_id: 500 } });
  await rejected;
  assert.throws(() => process.kill(pid, 0), error => isRecord(error) && error.code === "ESRCH");
  await worker.request({ id: 502, method: "chat", params: { ...mcpChat, text: "After abort" } });
  assert.equal(await readFile(join(paths.root, "agent/session.json"), "utf8"), pointer);
  const restartedPid = Number(await readFile(join(paths.workspace, "mcp.pid"), "utf8"));
  assert.notEqual(restartedPid, pid);
  await worker.close();
  assert.throws(() => process.kill(restartedPid, 0), error => isRecord(error) && error.code === "ESRCH");
});

test("a failed MCP reload keeps the previous servers and the next chat works", async t => {
  const paths = await fixture(t);
  const { worker } = await host(t, configuration(paths), () => ({ text: "Still here." }));
  await assert.rejects(worker.request({
    id: 2, method: "reload", params: { mcp: { servers: { broken: {
      command: join(paths.root, "missing-program"), args: [], env: {}, timeout_ms: 1_000, excluded_tools: [],
    } } } },
  }), /MCP/);
  assert.deepEqual(await worker.request({ id: 3, method: "mcp_status", params: {} }), []);
  await worker.request({ id: 4, method: "chat", params: { ...mcpChat, text: "After failed reload" } });
});
