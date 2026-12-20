import {readFileSync as read, writeFileSync} from 'node:fs'
import assert from 'node:assert/strict'
const base = process.argv[2]
const rom = new Uint8Array(read(base+'.nes'))
const csv = read(base+'.csv','utf8')
globalThis.self = globalThis
globalThis.fetch = async url => new Response(read(url), {headers:{'Content-Type':'application/wasm'}})
await import('./dist/worker.js')
async function request(data) {
  let result
  self.postMessage = value => result = value
  await self.onmessage({data})
  return result
}
assert.ok((await request({rom})).loaded)
assert.ok((await request({rom:new Uint8Array(8)})).error)
assert.equal((await request({pad:0})).rgba.length,256*240*4)
const result = await request({rom,csv})
assert.ok(!result.error,result.error)
if (process.argv[3]) writeFileSync(process.argv[3], result.csv)
console.log(result.sha, result.mismatch, 'mismatches / 600')
assert.equal(result.mismatch,0)
