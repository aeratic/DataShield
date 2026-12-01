import { chromium } from "playwright";
const b = await chromium.launch({ executablePath: process.env.HOME + "/Library/Caches/ms-playwright/chromium_headless_shell-1254/chrome-headless-shell-mac-arm64/chrome-headless-shell", args: ["--use-gl=angle","--use-angle=swiftshader"] });
const p = await b.newPage({ viewport: { width: 660, height: 400 }, deviceScaleFactor: 2 });
await p.goto("http://localhost:1420/"); await p.waitForTimeout(1500);
await p.evaluate(() => {
  document.documentElement.dataset.theme = "dark";
  const css = document.createElement("style");
  css.textContent = `.vcard,.brand,.asig,.amode,.akey-top,.addv,.anote,.bolts{display:none!important} .access .wave{opacity:1!important}`;
  document.head.append(css);
  // pixel bolt (cell 5px) from the top edge down between the two icons, with two branches
  const C = 5;
  const main = [[330,0],[330,5],[325,10],[325,15],[330,20],[330,25],[335,30],[335,35],[330,40],[330,45],[325,50],[325,55],[320,60],[320,65],[325,70],[325,75],[330,80],[330,85],[330,90],[335,95],[335,100],[340,105],[340,110],[335,115],[335,120],[330,125],[330,130],[330,135],[325,140],[325,145],[330,150],[330,155]];
  const br1 = [[325,50],[320,50],[315,55],[310,55],[305,60],[300,60],[295,65]];
  const br2 = [[335,100],[340,100],[345,105],[350,105],[355,110],[360,115]];
  const svgNS = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(svgNS, "svg");
  svg.setAttribute("viewBox", "0 0 660 400"); svg.style.cssText = "position:fixed;inset:0;width:660px;height:400px;z-index:50;pointer-events:none";
  const cell = (x,y,fill,op,pad=0) => { const r = document.createElementNS(svgNS,"rect"); r.setAttribute("x",x-pad); r.setAttribute("y",y-pad); r.setAttribute("width",C+2*pad); r.setAttribute("height",C+2*pad); r.setAttribute("fill",fill); r.setAttribute("opacity",op); svg.append(r); };
  for (const [x,y] of [...main,...br1,...br2]) cell(x,y,"#bad797",.22,5);
  for (const [x,y] of [...br1,...br2]) cell(x,y,"#bad797",.8);
  for (const [x,y] of main) cell(x,y,"#f2f0ea",.95);
  // pixel arrow from the app (180,220) to Applications (480,220): shaft + head, 5px cells
  const ax = 262, ay = 218;
  for (let i = 0; i < 26; i++) cell(ax + i*C, ay, "#bad797", .9);
  for (let k = 1; k <= 4; k++) { cell(ax + (25-k)*C, ay - k*C, "#bad797", .9); cell(ax + (25-k)*C, ay + k*C, "#bad797", .9); }
  document.body.append(svg);
  const lab = document.createElement("div");
  lab.textContent = "DRAG DATASHIELD INTO APPLICATIONS";
  lab.style.cssText = "position:fixed;left:0;right:0;top:318px;text-align:center;z-index:51;font:600 11px/1 Archivo,system-ui;letter-spacing:.22em;color:#bad797;opacity:.9";
  document.body.append(lab);
  const by = document.createElement("div");
  by.innerHTML = '<span style="font:500 9px/1 Instrument Sans,system-ui;color:#f2f0ea;opacity:.55;letter-spacing:.14em;margin-right:6px">by</span><span style="font:900 13px/1 Archivo,system-ui;color:#f2f0ea;letter-spacing:.06em;font-stretch:120%">ÆRATIC</span>';
  by.style.cssText = "position:fixed;left:0;right:0;top:362px;text-align:center;z-index:51";
  document.body.append(by);
});
await p.waitForTimeout(700);
await p.screenshot({ path: "/Users/parzival/Documents/Aeratic/DataShield/DataShield-GUI/design/dmg/dmg-background.png" });
await b.close();
