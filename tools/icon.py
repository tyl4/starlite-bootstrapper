import cairocffi as c, math
from PIL import Image
P=[(.30,-.40),(-.06,-.47),(-.30,-.22),(-.05,0),(.31,.26),(.03,.47),(-.30,.37)]
n=512;s=c.ImageSurface(c.FORMAT_ARGB32,n,n);x=c.Context(s)
r=112;x.new_path()
for a,b,t in((n-r,r,-90),(n-r,n-r,0),(r,n-r,90),(r,r,180)): x.arc(a,b,r,math.radians(t),math.radians(t+90))
x.close_path();x.set_source_rgb(.043,.055,.09);x.fill()
q=[(n/2+a*n*.68,n/2+b*n*.68) for a,b in P]
x.set_source_rgba(.79,.86,1,.75);x.set_line_width(13);x.set_line_join(c.LINE_JOIN_ROUND);x.move_to(*q[0]);[x.line_to(*p) for p in q[1:]];x.stroke()
for p,R in zip(q,(34,22,27,38,24,30,25)):
    x.arc(*p,R+9,0,7);x.set_source_rgb(.043,.055,.09);x.fill();x.arc(*p,R,0,7);x.set_source_rgb(.92,.95,1);x.fill()
s.write_to_png('src-tauri/icons/icon.png')
Image.open('src-tauri/icons/icon.png').save('src-tauri/icons/icon.ico',sizes=[(z,z) for z in(16,24,32,48,64,128,256)])
