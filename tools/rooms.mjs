// Run with Node 22+ against the local build.
import assert from 'node:assert/strict'
const origin='127.0.0.1:'+(process.env.PORT||3000)
const room=Math.floor(Math.random()*900000)+100000
const sockets=[]
const waitFor=async test=>{
  for(let i=0;i<150;i++){
    if(test()) return
    await new Promise(ok=>setTimeout(ok,40))
  }
  throw Error('Room state did not arrive')
}
const connect=i=>{
 const socket=new WebSocket('ws://'+origin+'/ws/'+room+'/Driver'+i)
 sockets.push(socket)
 socket.onmessage=e=>socket.state=JSON.parse(e.data)
 return socket
}
try{
 for (let path of ['/','/client.js','/client_bg.wasm']){
   const response=await fetch('http://'+origin+path,{method:'HEAD'})
   assert.equal(response.status,200)
   console.log(path,response.headers.get('content-type'),response.headers.get('content-length'))
 }
 const a=connect(0)
 await waitFor(()=>a.state)
 const b=connect(1)
 await waitFor(()=>a.state.names.length===2 && b.state)
 b.send(JSON.stringify({Traffic:0}))
 b.send(JSON.stringify({Design:[3,1,2,1]}))
 await waitFor(()=>a.state.designs[1][1]===1)
 assert.equal(a.state.density,1)
 a.send(JSON.stringify({Traffic:2}))
 a.send(JSON.stringify({Start:{bots:true,level:2}}))
 await waitFor(()=>b.state.racing && b.state.density===2 && a.state.racing)
 assert.equal(b.state.cars.length,6)
 assert.equal(a.state.level,2)
 assert.ok(b.state.time<0)
 b.send(JSON.stringify({Inputs:[[1,{steer:0,brake:0,throttle:1}]]}))
 await waitFor(()=>b.state.ack===1 && b.state.cars[1].vel[2]>0)
 console.log('Race countdown, bots, host permissions, design, traffic and input passed')
 a.send(JSON.stringify({Start:{bots:false,level:0}}))
 await waitFor(()=>!a.state.racing)
 for(let i=2;i<6;i++)connect(i)
 await waitFor(()=>sockets.every(s=>s.state?.names.length===6))
 const extra=connect(6)
 await waitFor(()=>extra.readyState===WebSocket.CLOSED)
 console.log('Six players connected, seventh rejected')
} finally {for(const s of sockets)s.close()}
