"""Lex Rust production string literals and error contexts for UI translation checks."""
from pathlib import Path
import re, json
ROOT = Path(__file__).resolve().parents[1]

def tokens(source):
    result=[];i=0
    while i<len(source):
        if source.startswith('//',i):
            n=source.find('\n',i);i=len(source) if n<0 else n;continue
        if source.startswith('/*',i):
            depth=1;i+=2
            while i<len(source) and depth:
                if source.startswith('/*',i):depth+=1;i+=2
                elif source.startswith('*/',i):depth-=1;i+=2
                else:i+=1
            continue
        raw=re.match(r'(?:br|r)(#*)"',source[i:])
        if raw:
            start=i;i+=raw.end();end=source.find('"'+raw[1],i)
            if end<0:raise ValueError('Unterminated raw literal')
            result.append(('string',source[i:end],start));i=end+1+len(raw[1]);continue
        quoted=re.match(r'(?:b|c)?"',source[i:])
        if quoted:
            start=i;i+=quoted.end();chars=[]
            while i<len(source) and source[i]!='"':
                if source[i]=='\\':chars.append(source[i:i+2]);i+=2
                else:chars.append(source[i]);i+=1
            value=''.join(chars)
            value=re.sub(r'\\u\{([0-9a-fA-F_]+)\}',lambda m:chr(int(m[1].replace('_',''),16)),value)
            value=value.replace('\\0','\\u0000')
            try:value=json.loads('"'+value.replace('\n','\\n').replace('\r','\\r')+'"')
            except ValueError:pass
            result.append(('string',value,start));i+=1;continue
        char=re.match(r"(?:b)?'(?:\\.|[^'\\\n])'",source[i:])
        if char:i+=char.end();continue
        word=re.match(r'[A-Za-z_][A-Za-z_0-9]*|::|\s+',source[i:])
        if word:
            if not word[0].isspace():result.append(('token',word[0],i))
            i+=word.end()
        else:result.append(('token',source[i],i));i+=1
    return result

def production(source):
    data=tokens(source);out=[];i=0
    while i<len(data):
        # cfg(test) modules/functions, including nested braces and quoted braces.
        if ''.join(t[1] for t in data[i:i+7])=='#[cfg(test)]':
            i+=7
            while i<len(data) and data[i][1] not in ('{',';'):i+=1
            if i==len(data):break
            if data[i][1]==';':i+=1;continue
            depth=1;i+=1
            while i<len(data) and depth:
                if data[i][0]!='string':
                    if data[i][1]=='{':depth+=1
                    elif data[i][1]=='}':depth-=1
                i+=1
            continue
        out.append(data[i]);i+=1
    return out

def inspect(source, file):
    data=production(source);display=set();rows=[];stack=[]
    # All literal leaves of an expression are included, including format! arguments,
    # conditional branches and nested calls. No source/line-wide translation exemption.
    def expression(start):
        depth=0;end=start
        for end in range(start,len(data)):
            kind,value,_=data[end]
            if kind=='string':continue
            if value in (',',';','}') and depth==0:break
            if value in ('(','{','['):depth+=1
            elif value in (')','}',']'):
                if depth==0:break
                depth-=1
        else:end=len(data)
        display.update(range(start,end))
    fields={'message','notice','reason','skip','license','probe_error','install_reason','notes'}
    # Helpers whose returned prose feeds a UI field through an intermediate variable.
    display_functions={'ignored','details','ffmpeg_license'}
    for i,(kind,value,_) in enumerate(data):
        if kind!='token':continue
        if value in (':','=') and i and data[i-1][1] in fields:expression(i+1)
        if value=='=':
            before=[t[1] for t in data[max(0,i-8):i]]
            if 'LOSSLESS_NOTICE' in before:expression(i+1)
        if value=='(' and i and data[i-1][1] in ('log','status','follow_up'):
            expression(i+1)
            # Arguments are individual expressions at this depth.
            depth=1;j=i+1
            while j<len(data) and depth:
                if data[j][0]!='string':
                    if data[j][1]=='(':depth+=1
                    elif data[j][1]==')':depth-=1
                if depth:display.add(j)
                j+=1
        if value=='(' and i and data[i-1][1] in ('push','push_str') and i>=3 and data[i-3][1] in ('warnings','notice','message'):expression(i+1)
        if value=='fn' and i+1<len(data) and data[i+1][1] in display_functions:
            j=i+2
            while j<len(data) and data[j][1]!='{':j+=1
            if j<len(data):expression(j)
    for i,(kind,value,pos) in enumerate(data):
        if kind=='token' and value=='(':
            j=i-1
            if j>=0 and data[j][1]=='!':j-=1
            callee=data[j][1] if j>=0 else ''
            # Token identity matters: joining tokens incorrectly turns `return Err`
            # into `returnErr`. Local error adapters are included as well.
            error=callee in {'Err','err','input','usage','unsupported','invalid','error','ok_or','ok_or_else','map_err'}
            error=error or (callee in {'Usage','Unsupported','Input','Limit','Verification','other','new'} and j>=2 and data[j-1][1]=='::' and data[j-2][1]=='Error')
            stack.append(error or bool(stack and stack[-1]))
        elif kind=='token' and value==')':
            if stack:stack.pop()
        elif kind=='string':
            before=''.join(t[1] for t in data[max(0,i-3):i])
            rows.append({'file':file,'line':source.count('\n',0,pos)+1,'text':value,'error':bool(stack and stack[-1]) or before.endswith('#[error('),'display':i in display or (file.endswith('external/inventory.rs') and value=='Unknown version')})
    return rows

def inventory():
    rows=[]
    for directory in ['crates/core/src','src-tauri/src','crates/cli/src']:
        for file in sorted((ROOT/directory).rglob('*.rs')):
            if file.name=='test_support.rs':continue # Included exclusively under cfg(test).
            rows.extend(inspect(file.read_text(encoding='utf-8'),file.relative_to(ROOT).as_posix()))
    return rows
if __name__=='__main__':print(json.dumps(inventory(),ensure_ascii=False))
