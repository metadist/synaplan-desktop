#!/usr/bin/env node
// A tiny offline stand-in for a Synaplan instance so the app can be run and
// demoed without a live server (DC3). It accepts pairing, lists a mock model,
// streams a short Anthropic-style SSE chat turn, and 403s on /admin.
//
// Usage: node tests/mock-server/server.mjs  (PORT env, default 8788)
// Then connect the app to http://localhost:8788: "Connect this computer"
// opens the stand-in connect page below, or pair with any code.
//
// PAIR_REFUSE=plan or PAIR_REFUSE=email makes pairing answer the 403 a server
// that sells plans gives an account without a plan or a confirmed address.

import { readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const PORT = Number(process.env.PORT ?? 8788)
const FIXTURES = join(dirname(fileURLToPath(import.meta.url)), '../fixtures/research-contract')

function fixture(name) {
  return readFileSync(join(FIXTURES, name), 'utf8')
}

function send(res, status, headers, body) {
  res.writeHead(status, headers)
  res.end(body)
}

function json(res, status, obj) {
  send(res, status, { 'content-type': 'application/json' }, JSON.stringify(obj))
}

function escapeHtml(text) {
  return text.replace(
    /[&<>"']/g,
    (ch) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[ch],
  )
}

// Stand-in for the web app's /connect/desktop page. The real page asks the
// person to sign in first; this one goes straight to the button. Like the
// real page it sends the browser to the loopback address only, with the
// state it was given and a pairing code.
function connectPage(url) {
  const port = Number(url.searchParams.get('port'))
  const state = url.searchParams.get('state') ?? ''
  const name = url.searchParams.get('name') ?? ''
  const usable =
    Number.isInteger(port) && port >= 1024 && port <= 65535 && /^[A-Za-z0-9_-]{32,128}$/.test(state)
  const body = usable
    ? `<p>Synaplan Desktop on <strong>${escapeHtml(name || 'this computer')}</strong> asks to connect to the mock account.</p>
       <p><a class="btn" id="connect" href="http://127.0.0.1:${port}/callback?code=MOCK2345&amp;state=${state}">Connect this computer</a></p>`
    : '<p>Open this page from Synaplan Desktop.</p>'
  return `<!doctype html><html><head><meta charset="utf-8"><title>Connect Synaplan Desktop (mock)</title>
<style>body{font:16px/1.5 system-ui,sans-serif;max-width:28rem;margin:4rem auto;padding:0 1rem}
.btn{display:inline-block;padding:.7rem 1.1rem;border-radius:8px;background:#2f6bff;color:#fff;text-decoration:none}</style>
</head><body><h1>Connect Synaplan Desktop</h1>${body}</body></html>`
}

const REFUSALS = {
  plan: { code: 'API_PLAN_REQUIRED', message: 'API keys are part of a paid plan.' },
  email: {
    code: 'API_ADDRESS_UNVERIFIED',
    message: 'Confirm your email address first: open the link we sent you, then create the key.',
  },
}

async function readBody(req) {
  const chunks = []
  for await (const chunk of req) chunks.push(chunk)
  return Buffer.concat(chunks).toString('utf8')
}

const SSE_EVENTS = [
  {
    event: 'message_start',
    data: {
      type: 'message_start',
      message: { id: 'msg_mock', role: 'assistant', model: 'mock-model', content: [] },
    },
  },
  {
    event: 'content_block_start',
    data: { type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } },
  },
  {
    event: 'content_block_delta',
    data: { type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text: 'PONG' } },
  },
  {
    event: 'content_block_delta',
    data: {
      type: 'content_block_delta',
      index: 0,
      delta: { type: 'text_delta', text: ' from the mock server.' },
    },
  },
  { event: 'content_block_stop', data: { type: 'content_block_stop', index: 0 } },
  { event: 'message_stop', data: { type: 'message_stop' } },
]

const server = createServer(async (req, res) => {
  const url = new URL(req.url ?? '/', `http://localhost:${PORT}`)
  const path = url.pathname

  if (path.startsWith('/admin')) {
    return json(res, 403, { error: 'forbidden' })
  }

  if (req.method === 'GET' && path === '/connect/desktop') {
    return send(res, 200, { 'content-type': 'text/html; charset=utf-8' }, connectPage(url))
  }

  if (req.method === 'POST' && path === '/api/v1/desktop/pair') {
    await readBody(req)
    const refusal = REFUSALS[process.env.PAIR_REFUSE ?? '']
    if (refusal) {
      return json(res, 403, { success: false, error: refusal.message, ...refusal })
    }
    return json(res, 201, {
      success: true,
      deviceId: 1,
      key: 'sk_test_mock_key_0000000000000000000000000000',
      apiBaseUrl: `http://localhost:${PORT}`,
      account: 'mock@example.com',
    })
  }

  if (req.method === 'GET' && path === '/v1/models') {
    return json(res, 200, { object: 'list', data: [{ id: 'mock-model', object: 'model' }] })
  }

  if (req.method === 'POST' && path === '/v1/messages') {
    await readBody(req)
    res.writeHead(200, {
      'content-type': 'text/event-stream',
      'cache-control': 'no-cache',
      connection: 'keep-alive',
    })
    let i = 0
    const timer = setInterval(() => {
      if (i >= SSE_EVENTS.length) {
        clearInterval(timer)
        res.end()
        return
      }
      const { event, data } = SSE_EVENTS[i++]
      res.write(`event: ${event}\ndata: ${JSON.stringify(data)}\n\n`)
    }, 120)
    req.on('close', () => clearInterval(timer))
    return
  }

  if (path === '/v1/research/capabilities' && req.method === 'GET') {
    if (process.env.RESEARCH_OFF === '1') {
      return json(res, 404, {
        error: 'feature_not_configured',
        module: 'research',
        docs: 'https://docs.synaplan.com/desktop',
      })
    }
    return send(res, 200, { 'content-type': 'application/json' }, fixture('capabilities.json'))
  }

  if (path === '/v1/research' && req.method === 'POST') {
    const body = await readBody(req)
    if (body.includes('chat_id')) {
      return json(res, 400, {
        error: { code: 'unknown_field', field: 'chat_id', message: 'Not accepted.' },
      })
    }
    return send(res, 201, { 'content-type': 'application/json' }, fixture('start-response.json'))
  }

  if (path === '/v1/research' && req.method === 'GET') {
    return json(res, 200, { runs: [] })
  }

  const run = path.match(/^\/v1\/research\/([^/]+)(?:\/(events|input|cancel|followups))?$/)
  if (run) {
    const tail = run[2]
    if (!tail && req.method === 'GET') {
      return send(res, 200, { 'content-type': 'application/json' }, fixture('state-complete.json'))
    }
    if (tail === 'events' && req.method === 'GET') {
      const name =
        url.searchParams.get('depth') === 'thorough'
          ? 'events-thorough-waiting.sse'
          : 'events-standard.sse'
      return send(res, 200, { 'content-type': 'text/event-stream' }, fixture(name))
    }
    if (tail === 'input' && req.method === 'POST') {
      await readBody(req)
      return send(res, 200, { 'content-type': 'application/json' }, fixture('state-gathering.json'))
    }
    if (tail === 'cancel' && req.method === 'POST') {
      return send(res, 200, { 'content-type': 'application/json' }, fixture('state-failed.json'))
    }
    if (tail === 'followups' && req.method === 'POST') {
      await readBody(req)
      return send(res, 201, { 'content-type': 'application/json' }, fixture('start-response.json'))
    }
    if (!tail && req.method === 'DELETE') {
      return send(res, 204, {}, '')
    }
  }

  return json(res, 404, { error: 'not found' })
})

server.listen(PORT, () => {
  console.log(`Synaplan mock server on http://localhost:${PORT}`)
  console.log('Connect the app to this URL, or pair with any pairing code.')
})
