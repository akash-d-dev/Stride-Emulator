for (const canvas of document.querySelectorAll("article canvas")) {
  const out = canvas.nextElementSibling;
  const {values, offset, step} = JSON.parse(out.nextElementSibling.textContent);
  const ctx = canvas.getContext("2d");
  const w = 960, x0 = 147, n = values.length;
  const x = i => x0 + w * i / n;
  const bands = ["Horizontal px", "Vertical px", "Packets", "Queue depth", "Queue µs", "Host gap ms"];
  const colors = ["#128a83", "#df782a"];
  const top = [0, 1, 4, 5, 6, 7].map(k => Math.max(1, ...values.map(r => Math.max(Math.abs(r[k]), k < 2 ? Math.abs(r[k+2]) : 0))));
  function draw(cursor) {
    ctx.clearRect(0, 0, 1120, 395);
    ctx.font = "13px Segoe UI";
    bands.forEach((name, j) => {
      const mid = j*43+26;
      ctx.fillStyle = "#233947";
      ctx.fillText(name, 0, mid-3);
      ctx.fillStyle = "#667c86";
      ctx.fillText("Peak " + +top[j].toFixed(2), 0, mid+12);
      ctx.fillStyle = "#edf4f5";
      ctx.fillRect(x0, mid-19, w, 39);
      const indices = j<2 ? [j,j+2] : [j+2];
      for (const [line,k] of indices.entries()) {
        ctx.strokeStyle = colors[line];
        ctx.lineWidth = line ? 1.4 : 2.4;
        ctx.beginPath();
        values.forEach((r,i) => {
          const y = j<2 ? mid-17*r[k]/top[j] : mid+17-34*r[k]/top[j];
          ctx.lineTo(x(i),y);
        });
        ctx.stroke();
      }
    });
    ["Camera", "Joystick", "Main button", "Scope", "Rebase"].forEach((name,j) => {
      const y = 267+j*21;
      ctx.fillStyle="#233947";
      ctx.fillText(name,0,y+12);
      ctx.fillStyle="#edf4f5";
      ctx.fillRect(x0,y,w,15);
      ctx.fillStyle=j===4 ? colors[1] : colors[0];
      values.forEach((r,i)=>{ if(r[8+j]) ctx.fillRect(x(i),y,Math.max(1,w/n),15); });
    });
    for(let i=0;i<=4;i++){
      ctx.fillStyle="#536570";
      ctx.fillText(((offset+i*(n-1)*step/4)/1000).toFixed(2)+" s",x(i*n/4)-24,390);
    }
    ctx.fillStyle="#d52c4c";
    ctx.fillRect(x(-offset/step),0,2,366);
    if(cursor!==null){
      const r=values[cursor];
      ctx.fillStyle="#173446";
      ctx.fillRect(x(cursor),0,1,366);
      out.textContent = ((offset+cursor*step)/1000).toFixed(3)+" s from marker · Mouse ["+r[0]+", "+r[1]+"] px · Camera ["+r[2]+", "+r[3]+"] px · "+r[4]+" packets · Queue "+r[5]+" / "+r[6]+" µs · Host "+(r[7] || "—")+" ms";
    } else out.textContent = "Hover over a sample to inspect it.";
  }
  canvas.onpointermove = e => draw(Math.max(0,Math.min(n-1, Math.floor((e.offsetX*1120/canvas.clientWidth-x0)*n/w))));
  canvas.onpointerleave = () => draw(null);
  draw(null);
}
