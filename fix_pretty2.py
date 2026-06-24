with open('rail-core/src/pretty.rs', 'r') as f:
    content = f.read()

# Fix all remaining single-line ProcDef::new calls ending with s(),
# Pattern: &arena, ..., b, s()),
import re

# Fix all multi-line CompositeDef calls that end with s(),
content = re.sub(
    r'(arena\.alloc_slice_fill_iter\(\[.*?\]\)),?', 
    r'\1',
    content
)

# Fix ActorState::new calls: add nid() before last )
content = re.sub(
    r'ActorState::new\(true, ident\("[^"]+"\), &\[]',  
    r'ActorState::new(true, ident("Idle"), &[]',
    content
)

with open('rail-core/src/pretty.rs', 'w') as f:
    f.write(content)
print('Done')
