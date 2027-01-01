"""Generate offline BlockEra wardrobe textures and 3D orthographic previews.

Input: Mint's publicly released CC0 1.0 Minecraft skins ZIP.
Source: https://mint.gg/free-minecraft-skins
Usage: python scripts/generate-dress-catalog.py /path/to/mint-minecraft-skins.zip
Requires Pillow. No external runtime service or proprietary editor assets.
"""
import base64
import collections
import io
import json
import math
import sys
import zipfile
from pathlib import Path
from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[1] / "src/assets/skins/dress-catalog"
SOURCE = "https://mint.gg/free-minecraft-skins"
SIZE = 64
# Coordinates follow skinFaceMask in skin-paint.ts. All assets use classic
# wide arms, and the launcher already aligns them to the slim model.
PARTS = [
    ("head", (0,0), (32,0), 8,8,8, (-4,24,-4)),
    ("torso",(16,16),(16,32),8,12,4,(-4,12,-2)),
    ("right-arm",(40,16),(40,32),4,12,4,(-8,12,-2)),
    ("left-arm",(32,48),(48,48),4,12,4,(4,12,-2)),
    ("right-leg",(0,16),(0,32),4,12,4,(-4,0,-2)),
    ("left-leg",(16,48),(0,48),4,12,4,(0,0,-2)),
]
def faces(origin,w,h,d):
    x,y=origin
    return [(x+d,y,w,d),(x+d+w,y,w,d),(x,y+d,d,h),
            (x+d,y+d,w,h),(x+d+w,y+d,d,h),(x+2*d+w,y+d,w,h)]
def encode(im, fmt):
    b=io.BytesIO()
    opts={"quality":89,"method":4,"alpha_quality":100} if fmt=="WEBP" else {"optimize":True}
    im.save(b,format=fmt,**opts)
    return base64.b64encode(b.getvalue()).decode()
def skin_palette(im):
    # Learn a donor's actual face skin tones, rather than assuming all
    # characters have the same complexion. Restrict to warm cheek/nose pixels.
    counts=collections.Counter()
    for x in range(8,16):
        for y in range(11,16):
            r,g,b,a=im.getpixel((x,y))
            if a and r-g>=3 and g-b>=0 and r-b<=125 and r>=45:
                counts[(r,g,b)]+=1
    if not counts: return []
    # The brightest of the most common cheek tones excludes darker hair
    # and mouth accents from the donor's skin palette.
    common=counts.most_common(8)
    peak=max(n for _,n in common)
    seed=max((c for c,n in common if n>=max(1,peak-1)),key=lambda c:sum(c))
    return [c for c,n in common if max(abs(c[i]-seed[i]) for i in range(3))<=45]
def similar_skin(c,palette):
    return any(max(abs(c[i]-p[i]) for i in range(3))<=18 and sum((c[i]-p[i])**2 for i in range(3))<=650 for p in palette)
def masked_texture(im, category, name):
    """Move the donor's clothing RGB from base to its matching outer UV.

    The output has no opaque base pixels; it therefore dresses the user's
    current character without replacing their base skin. Skin-toned exposed
    arms/legs/collars are excluded. Explicit existing outer pixels are kept.
    """
    out=Image.new("RGBA",(64,64))
    pal=skin_palette(im)
    for part,base,outer,w,h,d,_ in PARTS:
        if category=="head" and part!="head": continue
        if category=="top" and part not in ("torso","right-arm","left-arm"): continue
        if category in ("pants","shoes") and not part.endswith("leg"): continue
        if category=="accessories" and part not in ("head","torso"): continue
        for f,(b,o) in enumerate(zip(faces(base,w,h,d),faces(outer,w,h,d))):
            bx,by,fw,fh=b; ox,oy,_,_=o
            for v in range(fh):
                for u in range(fw):
                    if category in ("pants","shoes"):
                        shoe=f==1 or (f>=2 and v>=8)
                        if (category=="shoes")!=shoe: continue
                    src=im.getpixel((bx+u,by+v)); over=im.getpixel((ox+u,oy+v))
                    # Headwear exists on the overlay; do not copy donor faces.
                    if category=="head":
                        c=over
                        if f==1: continue
                    elif category=="accessories":
                        # Only existing overlay details around the head or upper
                        # torso, never a full skin or torso garment.
                        if part=="torso" and (f < 2 or v>3): continue
                        if part=="head" and (f<2 or v<2 or v>6): continue
                        c=over
                    else:
                        c=src
                        # Exposed hand/neck/leg skin should remain the user's.
                        might_be_skin=(part.endswith("arm") or part.endswith("leg") or (part=="torso" and (f==0 or (f>=2 and v<3))))
                        if might_be_skin and similar_skin(c,pal):
                            # Bare arms/legs normally span a row, not isolated
                            # pixels in patterned fabric of a similar tone.
                            naked_row=sum(similar_skin(im.getpixel((bx+col,by+v)),pal) for col in range(fw))>=math.ceil(fw*.65)
                            if part=="torso" or naked_row: c=(0,0,0,0)
                        if over[3]: c=over
                    if c[3]: out.putpixel((ox+u,oy+v),c)
    return out

# 3D orthographic thumbnail renderer. Each texel is projected as a real
# cuboid surface quad; no blurry flat drawing or single front atlas crop.
THETA=math.radians(26); ELEV=math.radians(12)
ct,st=math.cos(THETA),math.sin(THETA)
ce,se=math.cos(ELEV),math.sin(ELEV)
def project(p):
    x,y,z=p
    return (ct*x-st*z, -ce*y+se*(st*x+ct*z), ce*(st*x+ct*z)+se*y)
def face_point(f,u,v,w,h,d):
    # Face IDs: top, bottom, side, front, side, back. Visible x+ and z+.
    if f==0: return (u,h,v)
    if f==3: return (u,h-v,d)
    if f==4: return (w,h-v,d-u)
    raise ValueError(f)
def render(im, mannequin=False):
    polys=[]
    for part,base,outer,w,h,d,pos in PARTS:
        for use_outer,orig in [(False,base),(True,outer)]:
            expand=0.25 if use_outer else 0
            ox,oy,oz=pos
            if part.endswith("arm"): ox+=(-0.45 if part.startswith("right") else 0.45)
            if part.endswith("leg"): ox+=(-0.35 if part.startswith("right") else 0.35)
            for f in (0,3,4):
                tx,ty,fw,fh=faces(orig,w,h,d)[f]
                shade={0:1.10,3:1.0,4:.76}[f]
                for v in range(fh):
                    for u in range(fw):
                        rgba=(64,72,93,255) if mannequin and not use_outer else im.getpixel((tx+u,ty+v))
                        if rgba[3]==0: continue
                        pts=[]
                        for uu,vv in [(u,v),(u+1,v),(u+1,v+1),(u,v+1)]:
                            x,y,z=face_point(f,uu,vv,w,h,d)
                            pp=(ox-expand+x*(w+2*expand)/w,oy-expand+y*(h+2*expand)/h,oz-expand+z*(d+2*expand)/d)
                            pts.append(project(pp))
                        color=tuple(min(255,round(c*shade)) for c in rgba[:3])+(rgba[3],)
                        polys.append((sum(x[2] for x in pts)/4,pts,color))
    # Oversample projection edges, then retain sharp pixel texture at thumbnail scale.
    scale=5
    xlo=min(p[0] for _,pts,_ in polys for p in pts); xhi=max(p[0] for _,pts,_ in polys for p in pts)
    ylo=min(p[1] for _,pts,_ in polys for p in pts); yhi=max(p[1] for _,pts,_ in polys for p in pts)
    cx=(xlo+xhi)/2;cy=(ylo+yhi)/2
    canvas=Image.new("RGBA",(124,174))
    draw=ImageDraw.Draw(canvas)
    polys.sort(key=lambda i:i[0])
    for _,pts,color in polys:
        coords=[(round((x-cx)*scale+62),round((y-cy)*scale+87)) for x,y,_ in pts]
        draw.polygon(coords,fill=color)
    return canvas.resize((112,156),Image.Resampling.LANCZOS)
def title(slug):
    return slug.replace("-"," ").title()
def entry(slug,group,category,texture):
    return {"id":f"{group}-{slug}-{category}","name":title(slug),"group":group,
            "category":category,"texture":encode(texture,"PNG"),
            "preview":encode(render(texture,mannequin=category!="skins"),"WEBP")}

def main(path):
    z=zipfile.ZipFile(path)
    readme=z.read("README.txt").decode()
    if "CC0 1.0" not in readme: raise RuntimeError("The expected CC0 license is missing")
    OUT.mkdir(parents=True,exist_ok=True)
    for prior in OUT.glob("*.json"): prior.unlink()
    catalog=collections.defaultdict(list)
    seen=collections.defaultdict(set)
    # Clothing from identifiable outfits, not furry/robot/costume skin as clothes.
    excluded={"silver-android","copper-robot","white-robot","pond-frog","surfer-boy","pumpkin-onesie","snowman","reindeer","gingerbread-boy","gingerbread-girl","christmas-tree","present-box","yeti","santa-penguin","skeleton-suit","mummy","bed-sheet-ghost","lava-golem","ice-golem","slime-kid","green-alien"}
    winter={"santa-claus","mrs-claus","green-elf","candy-elf","nutcracker","ugly-sweater-tree","snowflake-sweater","cocoa-hoodie","ice-queen","frost-king","polar-explorer","white-bunny-coat","hockey-player","ski-racer","winter-angel","snow-leopard-hoodie","new-year-tux","new-year-dress","firework-hoodie","candy-cane-suit","winter-sweater"}
    spooky={"vampire-count","swamp-witch","little-devil","grim-reaper","plague-doctor"}
    hats_words=("hood","hoodie","hat","cap","onesie","helmet","knight","king","queen","princess","elf","santa","pilot","astronaut","ninja","mask","samurai","wizard","jester","pirate","firefighter","police","chef","hockey","ski","witch","scarecrow","hijab","gown","bunny","crown","diver")
    accessory_names={"street-mask","secret-agent","biker","neon-ninja","winter-coat-girl","bookworm-girl","bookish","moon-elf","plague-doctor","pirate-captain","red-cap-boy","hijab-girl"}
    for file in sorted(z.namelist()):
        if not file.endswith("-classic.png"): continue
        group,leaf=file.split("/")
        slug=leaf.removesuffix("-classic.png")
        im=Image.open(io.BytesIO(z.read(file))).convert("RGBA")
        if im.size!=(64,64): raise RuntimeError(file)
        catalog["skins"].append(entry(slug,group,"skins",im))
        clothes=(group in {"boys","girls","cool","cute","fantasy","jobs"} or slug in winter or slug in spooky) and slug not in excluded
        if not clothes: continue
        cats=["top","pants","shoes"]
        if any(word in slug.split("-") for word in hats_words): cats.append("head")
        if slug in accessory_names: cats.append("accessories")
        for cat in cats:
            texture=masked_texture(im,cat,slug)
            min_pixels={"top":100,"pants":50,"shoes":32,"head":20,"accessories":12}[cat]
            if texture.getchannel("A").histogram()[255]<min_pixels: continue
            if cat=="head":
                visible=sum(texture.crop((x,y,x+w,y+h)).getchannel("A").histogram()[255] for x,y,w,h in [faces((32,0),8,8,8)[f] for f in (0,3,4)])
                if visible<20: continue
            # Pixel-identical pieces from similar outfits are not duplicates in the catalog.
            fingerprint=texture.tobytes()
            if fingerprint in seen[cat]: continue
            seen[cat].add(fingerprint)
            catalog[cat].append(entry(slug,group,cat,texture))
    # Small chunks keep every lazy resource bounded. The UI only loads the
    # active category and renders a limited number of preview images.
    for cat,items in catalog.items():
        # Prioritize actual everyday clothing rather than costume armor.
        order={"cool":0,"boys":1,"girls":2,"cute":3,"winter":4,"fantasy":5,"jobs":6,"spooky":7}
        items.sort(key=lambda x:(order.get(x["group"],9),x["name"]))
        for i in range(0,len(items),12):
            with (OUT/f"{cat}-{i//12:02d}.json").open("w") as f:
                json.dump(items[i:i+12],f,separators=(",",":"))
                f.write("\n")
    counts={k:len(v) for k,v in catalog.items()}
    (OUT/"manifest.json").write_text(json.dumps({"source":SOURCE,"license":"CC0-1.0","counts":counts},indent=2)+"\n")
    (OUT/"LICENSE.txt").write_text(readme+"\nBlockEra derivatives: original source skins and clothing crops remapped to outer UVs, with original 3D orthographic thumbnail renders. Redistribution under CC0 1.0.\nhttps://creativecommons.org/publicdomain/zero/1.0/\n")
    print(counts)
if __name__=="__main__":
    main(sys.argv[1])
