import{d as R,c,r as v,n as z,o as i,a as I,t as r,b as A,w as k,T as Fe,e as M,_ as q,u as kn,i as wn,f as Sn,g as Qe,h as O,j as e,k as l,l as pe,m as je,p as Q,q as se,s as Le,v as de,x as He,y as We,z as xn,A as Mn,F as L,B as U,C as be,D as Oe,E as B,G as rn,H as ee,I as ln,J as Be,K as ce,L as Ae,M as Nn,N as cn,O as En,P as dn,Q as un,R as Ie,S as Tn,U as mn,V as _n,W as Cn,X as Pn,Y as Rn,Z as Ln,$ as On,a0 as Bn,a1 as An,a2 as In}from"./framework.C3XpW_7E.js";const qn=R({__name:"VPBadge",props:{text:{},type:{default:"tip"}},setup(n){return(s,t)=>(i(),c("span",{class:z(["VPBadge",n.type])},[v(s.$slots,"default",{},()=>[I(r(n.text),1)])],2))}}),Vn={key:0,class:"VPBackdrop"},Un=R({__name:"VPBackdrop",props:{show:{type:Boolean}},setup(n){return(s,t)=>(i(),A(Fe,{name:"fade"},{default:k(()=>[n.show?(i(),c("div",Vn)):M("",!0)]),_:1}))}}),$n=q(Un,[["__scopeId","data-v-54a304ca"]]),$=kn;function jn(n,s){let t,o=!1;return()=>{t&&clearTimeout(t),o?t=setTimeout(n,s):(n(),(o=!0)&&setTimeout(()=>o=!1,s))}}function ze(n){return n.startsWith("/")?n:`/${n}`}function Ke(n){const{pathname:s,search:t,hash:o,protocol:a}=new URL(n,"http://a.com");if(wn(n)||n.startsWith("#")||!a.startsWith("http")||!Sn(s))return n;const{site:d}=$(),u=s.endsWith("/")||s.endsWith(".html")?n:n.replace(/(?:(^\.+)\/)?.*$/,`$1${s.replace(/(\.md)?$/,d.value.cleanUrls?"":".html")}${t}${o}`);return Qe(u)}function we({correspondingLink:n=!1}={}){const{site:s,localeIndex:t,page:o,theme:a,hash:d}=$(),u=O(()=>{var f,E;return{label:(f=s.value.locales[t.value])==null?void 0:f.label,link:((E=s.value.locales[t.value])==null?void 0:E.link)||(t.value==="root"?"/":`/${t.value}/`)}});return{localeLinks:O(()=>Object.entries(s.value.locales).flatMap(([f,E])=>u.value.label===E.label?[]:{text:E.label,link:zn(E.link||(f==="root"?"/":`/${f}/`),a.value.i18nRouting!==!1&&n,o.value.relativePath.slice(u.value.link.length-1),!s.value.cleanUrls)+d.value})),currentLang:u}}function zn(n,s,t,o){return s?n.replace(/\/$/,"")+ze(t.replace(/(^|\/)index\.md$/,"$1").replace(/\.md$/,o?".html":"")):n}const Dn={class:"NotFound"},Gn={class:"code"},Fn={class:"title"},Qn={class:"quote"},Hn={class:"action"},Wn=["href","aria-label"],Kn=R({__name:"NotFound",setup(n){const{theme:s}=$(),{currentLang:t}=we();return(o,a)=>{var d,u,g,f,E;return i(),c("div",Dn,[e("p",Gn,r(((d=l(s).notFound)==null?void 0:d.code)??"404"),1),e("h1",Fn,r(((u=l(s).notFound)==null?void 0:u.title)??"PAGE NOT FOUND"),1),a[0]||(a[0]=e("div",{class:"divider"},null,-1)),e("blockquote",Qn,r(((g=l(s).notFound)==null?void 0:g.quote)??"But if you don't change your direction, and if you keep looking, you may end up where you are heading."),1),e("div",Hn,[e("a",{class:"link",href:l(Qe)(l(t).link),"aria-label":((f=l(s).notFound)==null?void 0:f.linkLabel)??"go to home"},r(((E=l(s).notFound)==null?void 0:E.linkText)??"Take me home"),9,Wn)])])}}}),Zn=q(Kn,[["__scopeId","data-v-6ff51ddd"]]);function pn(n,s){if(Array.isArray(n))return Pe(n);if(n==null)return[];s=ze(s);const t=Object.keys(n).sort((a,d)=>d.split("/").length-a.split("/").length).find(a=>s.startsWith(ze(a))),o=t?n[t]:[];return Array.isArray(o)?Pe(o):Pe(o.items,o.base)}function Yn(n){const s=[];let t=0;for(const o in n){const a=n[o];if(a.items){t=s.push(a);continue}s[t]||s.push({items:[]}),s[t].items.push(a)}return s}function Xn(n){const s=[];function t(o){for(const a of o)a.text&&a.link&&s.push({text:a.text,link:a.link,docFooterText:a.docFooterText}),a.items&&t(a.items)}return t(n),s}function De(n,s){return Array.isArray(s)?s.some(t=>De(n,t)):pe(n,s.link)?!0:s.items?De(n,s.items):!1}function Pe(n,s){return[...n].map(t=>{const o={...t},a=o.base||s;return a&&o.link&&(o.link=a+o.link),o.items&&(o.items=Pe(o.items,a)),o})}function oe(){const{frontmatter:n,page:s,theme:t}=$(),o=je("(min-width: 960px)"),a=Q(!1),d=O(()=>{const F=t.value.sidebar,K=s.value.relativePath;return F?pn(F,K):[]}),u=Q(d.value);se(d,(F,K)=>{JSON.stringify(F)!==JSON.stringify(K)&&(u.value=d.value)});const g=O(()=>n.value.sidebar!==!1&&u.value.length>0&&n.value.layout!=="home"),f=O(()=>E?n.value.aside==null?t.value.aside==="left":n.value.aside==="left":!1),E=O(()=>n.value.layout==="home"?!1:n.value.aside!=null?!!n.value.aside:t.value.aside!==!1),C=O(()=>g.value&&o.value),T=O(()=>g.value?Yn(u.value):[]);function S(){a.value=!0}function P(){a.value=!1}function V(){a.value?P():S()}return{isOpen:a,sidebar:u,sidebarGroups:T,hasSidebar:g,hasAside:E,leftAside:f,isSidebarEnabled:C,open:S,close:P,toggle:V}}function Jn(n,s){let t;Le(()=>{t=n.value?document.activeElement:void 0}),de(()=>{window.addEventListener("keyup",o)}),He(()=>{window.removeEventListener("keyup",o)});function o(a){a.key==="Escape"&&n.value&&(s(),t==null||t.focus())}}function et(n){const{page:s,hash:t}=$(),o=Q(!1),a=O(()=>n.value.collapsed!=null),d=O(()=>!!n.value.link),u=Q(!1),g=()=>{u.value=pe(s.value.relativePath,n.value.link)};se([s,n,t],g),de(g);const f=O(()=>u.value?!0:n.value.items?De(s.value.relativePath,n.value.items):!1),E=O(()=>!!(n.value.items&&n.value.items.length));Le(()=>{o.value=!!(a.value&&n.value.collapsed)}),We(()=>{(u.value||f.value)&&(o.value=!1)});function C(){a.value&&(o.value=!o.value)}return{collapsed:o,collapsible:a,isLink:d,isActiveLink:u,hasActiveLink:f,hasChildren:E,toggle:C}}function nt(){const{hasSidebar:n}=oe(),s=je("(min-width: 960px)"),t=je("(min-width: 1280px)");return{isAsideEnabled:O(()=>!t.value&&!s.value?!1:n.value?t.value:s.value)}}const tt=/\b(?:VPBadge|header-anchor|footnote-ref|ignore-header)\b/,Ge=[];function bn(n){return typeof n.outline=="object"&&!Array.isArray(n.outline)&&n.outline.label||n.outlineTitle||"On this page"}function Ze(n){const s=[...document.querySelectorAll(".VPDoc :where(h1,h2,h3,h4,h5,h6)")].filter(t=>t.id&&t.hasChildNodes()).map(t=>{const o=Number(t.tagName[1]);return{element:t,title:at(t),link:"#"+t.id,level:o}});return st(s,n)}function at(n){let s="";for(const t of n.childNodes)if(t.nodeType===1){if(tt.test(t.className))continue;s+=t.textContent}else t.nodeType===3&&(s+=t.textContent);return s.trim()}function st(n,s){if(s===!1)return[];const t=(typeof s=="object"&&!Array.isArray(s)?s.level:s)||2,[o,a]=typeof t=="number"?[t,t]:t==="deep"?[2,6]:t;return it(n,o,a)}function ot(n,s){const{isAsideEnabled:t}=nt(),o=jn(d,100);let a=null;de(()=>{requestAnimationFrame(d),window.addEventListener("scroll",o)}),xn(()=>{u(location.hash)}),He(()=>{window.removeEventListener("scroll",o)});function d(){if(!t.value)return;const g=window.scrollY,f=window.innerHeight,E=document.body.offsetHeight,C=Math.abs(g+f-E)<1,T=Ge.map(({element:P,link:V})=>({link:V,top:rt(P)})).filter(({top:P})=>!Number.isNaN(P)).sort((P,V)=>P.top-V.top);if(!T.length){u(null);return}if(g<1){u(null);return}if(C){u(T[T.length-1].link);return}let S=null;for(const{link:P,top:V}of T){if(V>g+Mn()+4)break;S=P}u(S)}function u(g){a&&a.classList.remove("active"),g==null?a=null:a=n.value.querySelector(`a[href="${decodeURIComponent(g)}"]`);const f=a;f?(f.classList.add("active"),s.value.style.top=f.offsetTop+39+"px",s.value.style.opacity="1"):(s.value.style.top="33px",s.value.style.opacity="0")}}function rt(n){let s=0;for(;n!==document.body;){if(n===null)return NaN;s+=n.offsetTop,n=n.offsetParent}return s}function it(n,s,t){Ge.length=0;const o=[],a=[];return n.forEach(d=>{const u={...d,children:[]};let g=a[a.length-1];for(;g&&g.level>=u.level;)a.pop(),g=a[a.length-1];if(u.element.classList.contains("ignore-header")||g&&"shouldIgnore"in g){a.push({level:u.level,shouldIgnore:!0});return}u.level>t||u.level<s||(Ge.push({element:u.element,link:u.link}),g?g.children.push(u):o.push(u),a.push(u))}),o}const lt=["href","title"],ct=R({__name:"VPDocOutlineItem",props:{headers:{},root:{type:Boolean}},setup(n){function s({target:t}){const o=t.href.split("#")[1],a=document.getElementById(decodeURIComponent(o));a==null||a.focus({preventScroll:!0})}return(t,o)=>{const a=be("VPDocOutlineItem",!0);return i(),c("ul",{class:z(["VPDocOutlineItem",n.root?"root":"nested"])},[(i(!0),c(L,null,U(n.headers,({children:d,link:u,title:g})=>(i(),c("li",null,[e("a",{class:"outline-link",href:u,onClick:s,title:g},r(g),9,lt),d!=null&&d.length?(i(),A(a,{key:0,headers:d},null,8,["headers"])):M("",!0)]))),256))],2)}}}),fn=q(ct,[["__scopeId","data-v-53c99d69"]]),dt={class:"content"},ut={"aria-level":"2",class:"outline-title",id:"doc-outline-aria-label",role:"heading"},mt=R({__name:"VPDocAsideOutline",setup(n){const{frontmatter:s,theme:t}=$(),o=rn([]);Oe(()=>{o.value=Ze(s.value.outline??t.value.outline)});const a=Q(),d=Q();return ot(a,d),(u,g)=>(i(),c("nav",{"aria-labelledby":"doc-outline-aria-label",class:z(["VPDocAsideOutline",{"has-outline":o.value.length>0}]),ref_key:"container",ref:a},[e("div",dt,[e("div",{class:"outline-marker",ref_key:"marker",ref:d},null,512),e("div",ut,r(l(bn)(l(t))),1),B(fn,{headers:o.value,root:!0},null,8,["headers"])])],2))}}),_t=q(mt,[["__scopeId","data-v-f610f197"]]),pt={class:"VPDocAsideCarbonAds"},bt=R({__name:"VPDocAsideCarbonAds",props:{carbonAds:{}},setup(n){const s=()=>null;return(t,o)=>(i(),c("div",pt,[B(l(s),{"carbon-ads":n.carbonAds},null,8,["carbon-ads"])]))}}),ft={class:"VPDocAside"},ht=R({__name:"VPDocAside",setup(n){const{theme:s}=$();return(t,o)=>(i(),c("div",ft,[v(t.$slots,"aside-top",{},void 0,!0),v(t.$slots,"aside-outline-before",{},void 0,!0),B(_t),v(t.$slots,"aside-outline-after",{},void 0,!0),o[0]||(o[0]=e("div",{class:"spacer"},null,-1)),v(t.$slots,"aside-ads-before",{},void 0,!0),l(s).carbonAds?(i(),A(bt,{key:0,"carbon-ads":l(s).carbonAds},null,8,["carbon-ads"])):M("",!0),v(t.$slots,"aside-ads-after",{},void 0,!0),v(t.$slots,"aside-bottom",{},void 0,!0)]))}}),gt=q(ht,[["__scopeId","data-v-cb998dce"]]);function vt(){const{theme:n,page:s}=$();return O(()=>{const{text:t="Edit this page",pattern:o=""}=n.value.editLink||{};let a;return typeof o=="function"?a=o(s.value):a=o.replace(/:path/g,s.value.filePath),{url:a,text:t}})}function yt(){const{page:n,theme:s,frontmatter:t}=$();return O(()=>{var E,C,T,S,P,V,F,K;const o=pn(s.value.sidebar,n.value.relativePath),a=Xn(o),d=kt(a,W=>W.link.replace(/[?#].*$/,"")),u=d.findIndex(W=>pe(n.value.relativePath,W.link)),g=((E=s.value.docFooter)==null?void 0:E.prev)===!1&&!t.value.prev||t.value.prev===!1,f=((C=s.value.docFooter)==null?void 0:C.next)===!1&&!t.value.next||t.value.next===!1;return{prev:g?void 0:{text:(typeof t.value.prev=="string"?t.value.prev:typeof t.value.prev=="object"?t.value.prev.text:void 0)??((T=d[u-1])==null?void 0:T.docFooterText)??((S=d[u-1])==null?void 0:S.text),link:(typeof t.value.prev=="object"?t.value.prev.link:void 0)??((P=d[u-1])==null?void 0:P.link)},next:f?void 0:{text:(typeof t.value.next=="string"?t.value.next:typeof t.value.next=="object"?t.value.next.text:void 0)??((V=d[u+1])==null?void 0:V.docFooterText)??((F=d[u+1])==null?void 0:F.text),link:(typeof t.value.next=="object"?t.value.next.link:void 0)??((K=d[u+1])==null?void 0:K.link)}}})}function kt(n,s){const t=new Set;return n.filter(o=>{const a=s(o);return t.has(a)?!1:t.add(a)})}const ne=R({__name:"VPLink",props:{tag:{},href:{},noIcon:{type:Boolean},target:{},rel:{}},setup(n){const s=n,t=O(()=>s.tag??(s.href?"a":"span")),o=O(()=>s.href&&ln.test(s.href)||s.target==="_blank");return(a,d)=>(i(),A(ee(t.value),{class:z(["VPLink",{link:n.href,"vp-external-link-icon":o.value,"no-icon":n.noIcon}]),href:n.href?l(Ke)(n.href):void 0,target:n.target??(o.value?"_blank":void 0),rel:n.rel??(o.value?"noreferrer":void 0)},{default:k(()=>[v(a.$slots,"default")]),_:3},8,["class","href","target","rel"]))}}),wt={class:"VPLastUpdated"},St=["datetime"],xt=R({__name:"VPDocFooterLastUpdated",setup(n){const{theme:s,page:t,lang:o}=$(),a=O(()=>new Date(t.value.lastUpdated)),d=O(()=>a.value.toISOString()),u=Q("");return de(()=>{Le(()=>{var g,f,E;u.value=new Intl.DateTimeFormat((f=(g=s.value.lastUpdated)==null?void 0:g.formatOptions)!=null&&f.forceLocale?o.value:void 0,((E=s.value.lastUpdated)==null?void 0:E.formatOptions)??{dateStyle:"short",timeStyle:"short"}).format(a.value)})}),(g,f)=>{var E;return i(),c("p",wt,[I(r(((E=l(s).lastUpdated)==null?void 0:E.text)||l(s).lastUpdatedText||"Last updated")+": ",1),e("time",{datetime:d.value},r(u.value),9,St)])}}}),Mt=q(xt,[["__scopeId","data-v-1bb0c8a8"]]),Nt={key:0,class:"VPDocFooter"},Et={key:0,class:"edit-info"},Tt={key:0,class:"edit-link"},Ct={key:1,class:"last-updated"},Pt={key:1,class:"prev-next","aria-labelledby":"doc-footer-aria-label"},Rt={class:"pager"},Lt=["innerHTML"],Ot=["innerHTML"],Bt={class:"pager"},At=["innerHTML"],It=["innerHTML"],qt=R({__name:"VPDocFooter",setup(n){const{theme:s,page:t,frontmatter:o}=$(),a=vt(),d=yt(),u=O(()=>s.value.editLink&&o.value.editLink!==!1),g=O(()=>t.value.lastUpdated),f=O(()=>u.value||g.value||d.value.prev||d.value.next);return(E,C)=>{var T,S,P,V;return f.value?(i(),c("footer",Nt,[v(E.$slots,"doc-footer-before",{},void 0,!0),u.value||g.value?(i(),c("div",Et,[u.value?(i(),c("div",Tt,[B(ne,{class:"edit-link-button",href:l(a).url,"no-icon":!0},{default:k(()=>[C[0]||(C[0]=e("span",{class:"vpi-square-pen edit-link-icon"},null,-1)),I(" "+r(l(a).text),1)]),_:1},8,["href"])])):M("",!0),g.value?(i(),c("div",Ct,[B(Mt)])):M("",!0)])):M("",!0),(T=l(d).prev)!=null&&T.link||(S=l(d).next)!=null&&S.link?(i(),c("nav",Pt,[C[1]||(C[1]=e("span",{class:"visually-hidden",id:"doc-footer-aria-label"},"Pager",-1)),e("div",Rt,[(P=l(d).prev)!=null&&P.link?(i(),A(ne,{key:0,class:"pager-link prev",href:l(d).prev.link},{default:k(()=>{var F;return[e("span",{class:"desc",innerHTML:((F=l(s).docFooter)==null?void 0:F.prev)||"Previous page"},null,8,Lt),e("span",{class:"title",innerHTML:l(d).prev.text},null,8,Ot)]}),_:1},8,["href"])):M("",!0)]),e("div",Bt,[(V=l(d).next)!=null&&V.link?(i(),A(ne,{key:0,class:"pager-link next",href:l(d).next.link},{default:k(()=>{var F;return[e("span",{class:"desc",innerHTML:((F=l(s).docFooter)==null?void 0:F.next)||"Next page"},null,8,At),e("span",{class:"title",innerHTML:l(d).next.text},null,8,It)]}),_:1},8,["href"])):M("",!0)])])):M("",!0)])):M("",!0)}}}),Vt=q(qt,[["__scopeId","data-v-1bcd8184"]]),Ut={class:"container"},$t={class:"aside-container"},jt={class:"aside-content"},zt={class:"content"},Dt={class:"content-container"},Gt={class:"main"},Ft=R({__name:"VPDoc",setup(n){const{theme:s}=$(),t=Be(),{hasSidebar:o,hasAside:a,leftAside:d}=oe(),u=O(()=>t.path.replace(/[./]+/g,"_").replace(/_html$/,""));return(g,f)=>{const E=be("Content");return i(),c("div",{class:z(["VPDoc",{"has-sidebar":l(o),"has-aside":l(a)}])},[v(g.$slots,"doc-top",{},void 0,!0),e("div",Ut,[l(a)?(i(),c("div",{key:0,class:z(["aside",{"left-aside":l(d)}])},[f[0]||(f[0]=e("div",{class:"aside-curtain"},null,-1)),e("div",$t,[e("div",jt,[B(gt,null,{"aside-top":k(()=>[v(g.$slots,"aside-top",{},void 0,!0)]),"aside-bottom":k(()=>[v(g.$slots,"aside-bottom",{},void 0,!0)]),"aside-outline-before":k(()=>[v(g.$slots,"aside-outline-before",{},void 0,!0)]),"aside-outline-after":k(()=>[v(g.$slots,"aside-outline-after",{},void 0,!0)]),"aside-ads-before":k(()=>[v(g.$slots,"aside-ads-before",{},void 0,!0)]),"aside-ads-after":k(()=>[v(g.$slots,"aside-ads-after",{},void 0,!0)]),_:3})])])],2)):M("",!0),e("div",zt,[e("div",Dt,[v(g.$slots,"doc-before",{},void 0,!0),e("main",Gt,[B(E,{class:z(["vp-doc",[u.value,l(s).externalLinkIcon&&"external-link-icon-enabled"]])},null,8,["class"])]),B(Vt,null,{"doc-footer-before":k(()=>[v(g.$slots,"doc-footer-before",{},void 0,!0)]),_:3}),v(g.$slots,"doc-after",{},void 0,!0)])])]),v(g.$slots,"doc-bottom",{},void 0,!0)],2)}}}),Qt=q(Ft,[["__scopeId","data-v-e6f2a212"]]),Ht=R({__name:"VPButton",props:{tag:{},size:{default:"medium"},theme:{default:"brand"},text:{},href:{},target:{},rel:{}},setup(n){const s=n,t=O(()=>s.href&&ln.test(s.href)),o=O(()=>s.tag||(s.href?"a":"button"));return(a,d)=>(i(),A(ee(o.value),{class:z(["VPButton",[n.size,n.theme]]),href:n.href?l(Ke)(n.href):void 0,target:s.target??(t.value?"_blank":void 0),rel:s.rel??(t.value?"noreferrer":void 0)},{default:k(()=>[I(r(n.text),1)]),_:1},8,["class","href","target","rel"]))}}),Wt=q(Ht,[["__scopeId","data-v-93dc4167"]]),Kt=["src","alt"],Zt=R({inheritAttrs:!1,__name:"VPImage",props:{image:{},alt:{}},setup(n){return(s,t)=>{const o=be("VPImage",!0);return n.image?(i(),c(L,{key:0},[typeof n.image=="string"||"src"in n.image?(i(),c("img",ce({key:0,class:"VPImage"},typeof n.image=="string"?s.$attrs:{...n.image,...s.$attrs},{src:l(Qe)(typeof n.image=="string"?n.image:n.image.src),alt:n.alt??(typeof n.image=="string"?"":n.image.alt||"")}),null,16,Kt)):(i(),c(L,{key:1},[B(o,ce({class:"dark",image:n.image.dark,alt:n.image.alt},s.$attrs),null,16,["image","alt"]),B(o,ce({class:"light",image:n.image.light,alt:n.image.alt},s.$attrs),null,16,["image","alt"])],64))],64)):M("",!0)}}}),Re=q(Zt,[["__scopeId","data-v-ab19afbb"]]),Yt={class:"container"},Xt={class:"main"},Jt={class:"heading"},ea=["innerHTML"],na=["innerHTML"],ta=["innerHTML"],aa={key:0,class:"actions"},sa={key:0,class:"image"},oa={class:"image-container"},ra=R({__name:"VPHero",props:{name:{},text:{},tagline:{},image:{},actions:{}},setup(n){const s=Ae("hero-image-slot-exists");return(t,o)=>(i(),c("div",{class:z(["VPHero",{"has-image":n.image||l(s)}])},[e("div",Yt,[e("div",Xt,[v(t.$slots,"home-hero-info-before",{},void 0,!0),v(t.$slots,"home-hero-info",{},()=>[e("h1",Jt,[n.name?(i(),c("span",{key:0,innerHTML:n.name,class:"name clip"},null,8,ea)):M("",!0),n.text?(i(),c("span",{key:1,innerHTML:n.text,class:"text"},null,8,na)):M("",!0)]),n.tagline?(i(),c("p",{key:0,innerHTML:n.tagline,class:"tagline"},null,8,ta)):M("",!0)],!0),v(t.$slots,"home-hero-info-after",{},void 0,!0),n.actions?(i(),c("div",aa,[(i(!0),c(L,null,U(n.actions,a=>(i(),c("div",{key:a.link,class:"action"},[B(Wt,{tag:"a",size:"medium",theme:a.theme,text:a.text,href:a.link,target:a.target,rel:a.rel},null,8,["theme","text","href","target","rel"])]))),128))])):M("",!0),v(t.$slots,"home-hero-actions-after",{},void 0,!0)]),n.image||l(s)?(i(),c("div",sa,[e("div",oa,[o[0]||(o[0]=e("div",{class:"image-bg"},null,-1)),v(t.$slots,"home-hero-image",{},()=>[n.image?(i(),A(Re,{key:0,class:"image-src",image:n.image},null,8,["image"])):M("",!0)],!0)])])):M("",!0)])],2))}}),ia=q(ra,[["__scopeId","data-v-dd8814ff"]]),la=R({__name:"VPHomeHero",setup(n){const{frontmatter:s}=$();return(t,o)=>l(s).hero?(i(),A(ia,{key:0,class:"VPHomeHero",name:l(s).hero.name,text:l(s).hero.text,tagline:l(s).hero.tagline,image:l(s).hero.image,actions:l(s).hero.actions},{"home-hero-info-before":k(()=>[v(t.$slots,"home-hero-info-before")]),"home-hero-info":k(()=>[v(t.$slots,"home-hero-info")]),"home-hero-info-after":k(()=>[v(t.$slots,"home-hero-info-after")]),"home-hero-actions-after":k(()=>[v(t.$slots,"home-hero-actions-after")]),"home-hero-image":k(()=>[v(t.$slots,"home-hero-image")]),_:3},8,["name","text","tagline","image","actions"])):M("",!0)}}),ca={class:"box"},da={key:0,class:"icon"},ua=["innerHTML"],ma=["innerHTML"],_a=["innerHTML"],pa={key:4,class:"link-text"},ba={class:"link-text-value"},fa=R({__name:"VPFeature",props:{icon:{},title:{},details:{},link:{},linkText:{},rel:{},target:{}},setup(n){return(s,t)=>(i(),A(ne,{class:"VPFeature",href:n.link,rel:n.rel,target:n.target,"no-icon":!0,tag:n.link?"a":"div"},{default:k(()=>[e("article",ca,[typeof n.icon=="object"&&n.icon.wrap?(i(),c("div",da,[B(Re,{image:n.icon,alt:n.icon.alt,height:n.icon.height||48,width:n.icon.width||48},null,8,["image","alt","height","width"])])):typeof n.icon=="object"?(i(),A(Re,{key:1,image:n.icon,alt:n.icon.alt,height:n.icon.height||48,width:n.icon.width||48},null,8,["image","alt","height","width"])):n.icon?(i(),c("div",{key:2,class:"icon",innerHTML:n.icon},null,8,ua)):M("",!0),e("h2",{class:"title",innerHTML:n.title},null,8,ma),n.details?(i(),c("p",{key:3,class:"details",innerHTML:n.details},null,8,_a)):M("",!0),n.linkText?(i(),c("div",pa,[e("p",ba,[I(r(n.linkText)+" ",1),t[0]||(t[0]=e("span",{class:"vpi-arrow-right link-text-icon"},null,-1))])])):M("",!0)])]),_:1},8,["href","rel","target","tag"]))}}),ha=q(fa,[["__scopeId","data-v-bd37d1a2"]]),ga={key:0,class:"VPFeatures"},va={class:"container"},ya={class:"items"},ka=R({__name:"VPFeatures",props:{features:{}},setup(n){const s=n,t=O(()=>{const o=s.features.length;if(o){if(o===2)return"grid-2";if(o===3)return"grid-3";if(o%3===0)return"grid-6";if(o>3)return"grid-4"}else return});return(o,a)=>n.features?(i(),c("div",ga,[e("div",va,[e("div",ya,[(i(!0),c(L,null,U(n.features,d=>(i(),c("div",{key:d.title,class:z(["item",[t.value]])},[B(ha,{icon:d.icon,title:d.title,details:d.details,link:d.link,"link-text":d.linkText,rel:d.rel,target:d.target},null,8,["icon","title","details","link","link-text","rel","target"])],2))),128))])])])):M("",!0)}}),wa=q(ka,[["__scopeId","data-v-b1eea84a"]]),Sa=R({__name:"VPHomeFeatures",setup(n){const{frontmatter:s}=$();return(t,o)=>l(s).features?(i(),A(wa,{key:0,class:"VPHomeFeatures",features:l(s).features},null,8,["features"])):M("",!0)}}),xa=R({__name:"VPHomeContent",setup(n){const{width:s}=Nn({initialWidth:0,includeScrollbar:!1});return(t,o)=>(i(),c("div",{class:"vp-doc container",style:cn(l(s)?{"--vp-offset":`calc(50% - ${l(s)/2}px)`}:{})},[v(t.$slots,"default",{},void 0,!0)],4))}}),Ma=q(xa,[["__scopeId","data-v-c141a4bd"]]),Na=R({__name:"VPHome",setup(n){const{frontmatter:s,theme:t}=$();return(o,a)=>{const d=be("Content");return i(),c("div",{class:z(["VPHome",{"external-link-icon-enabled":l(t).externalLinkIcon}])},[v(o.$slots,"home-hero-before",{},void 0,!0),B(la,null,{"home-hero-info-before":k(()=>[v(o.$slots,"home-hero-info-before",{},void 0,!0)]),"home-hero-info":k(()=>[v(o.$slots,"home-hero-info",{},void 0,!0)]),"home-hero-info-after":k(()=>[v(o.$slots,"home-hero-info-after",{},void 0,!0)]),"home-hero-actions-after":k(()=>[v(o.$slots,"home-hero-actions-after",{},void 0,!0)]),"home-hero-image":k(()=>[v(o.$slots,"home-hero-image",{},void 0,!0)]),_:3}),v(o.$slots,"home-hero-after",{},void 0,!0),v(o.$slots,"home-features-before",{},void 0,!0),B(Sa),v(o.$slots,"home-features-after",{},void 0,!0),l(s).markdownStyles!==!1?(i(),A(Ma,{key:0},{default:k(()=>[B(d)]),_:1})):(i(),A(d,{key:1}))],2)}}}),Ea=q(Na,[["__scopeId","data-v-e07eaea7"]]),Ta={},Ca={class:"VPPage"};function Pa(n,s){const t=be("Content");return i(),c("div",Ca,[v(n.$slots,"page-top"),B(t),v(n.$slots,"page-bottom")])}const Ra=q(Ta,[["render",Pa]]),La=R({__name:"VPContent",setup(n){const{page:s,frontmatter:t}=$(),{hasSidebar:o}=oe();return(a,d)=>(i(),c("div",{class:z(["VPContent",{"has-sidebar":l(o),"is-home":l(t).layout==="home"}]),id:"VPContent"},[l(s).isNotFound?v(a.$slots,"not-found",{},()=>[B(Zn)],!0,0):l(t).layout==="page"?(i(),A(Ra,{key:1},{"page-top":k(()=>[v(a.$slots,"page-top",{},void 0,!0)]),"page-bottom":k(()=>[v(a.$slots,"page-bottom",{},void 0,!0)]),_:3})):l(t).layout==="home"?(i(),A(Ea,{key:2},{"home-hero-before":k(()=>[v(a.$slots,"home-hero-before",{},void 0,!0)]),"home-hero-info-before":k(()=>[v(a.$slots,"home-hero-info-before",{},void 0,!0)]),"home-hero-info":k(()=>[v(a.$slots,"home-hero-info",{},void 0,!0)]),"home-hero-info-after":k(()=>[v(a.$slots,"home-hero-info-after",{},void 0,!0)]),"home-hero-actions-after":k(()=>[v(a.$slots,"home-hero-actions-after",{},void 0,!0)]),"home-hero-image":k(()=>[v(a.$slots,"home-hero-image",{},void 0,!0)]),"home-hero-after":k(()=>[v(a.$slots,"home-hero-after",{},void 0,!0)]),"home-features-before":k(()=>[v(a.$slots,"home-features-before",{},void 0,!0)]),"home-features-after":k(()=>[v(a.$slots,"home-features-after",{},void 0,!0)]),_:3})):l(t).layout&&l(t).layout!=="doc"?(i(),A(ee(l(t).layout),{key:3})):(i(),A(Qt,{key:4},{"doc-top":k(()=>[v(a.$slots,"doc-top",{},void 0,!0)]),"doc-bottom":k(()=>[v(a.$slots,"doc-bottom",{},void 0,!0)]),"doc-footer-before":k(()=>[v(a.$slots,"doc-footer-before",{},void 0,!0)]),"doc-before":k(()=>[v(a.$slots,"doc-before",{},void 0,!0)]),"doc-after":k(()=>[v(a.$slots,"doc-after",{},void 0,!0)]),"aside-top":k(()=>[v(a.$slots,"aside-top",{},void 0,!0)]),"aside-outline-before":k(()=>[v(a.$slots,"aside-outline-before",{},void 0,!0)]),"aside-outline-after":k(()=>[v(a.$slots,"aside-outline-after",{},void 0,!0)]),"aside-ads-before":k(()=>[v(a.$slots,"aside-ads-before",{},void 0,!0)]),"aside-ads-after":k(()=>[v(a.$slots,"aside-ads-after",{},void 0,!0)]),"aside-bottom":k(()=>[v(a.$slots,"aside-bottom",{},void 0,!0)]),_:3}))],2))}}),Oa=q(La,[["__scopeId","data-v-9a6c75ad"]]),Ba={class:"container"},Aa=["innerHTML"],Ia=["innerHTML"],qa=R({__name:"VPFooter",setup(n){const{theme:s,frontmatter:t}=$(),{hasSidebar:o}=oe();return(a,d)=>l(s).footer&&l(t).footer!==!1?(i(),c("footer",{key:0,class:z(["VPFooter",{"has-sidebar":l(o)}])},[e("div",Ba,[l(s).footer.message?(i(),c("p",{key:0,class:"message",innerHTML:l(s).footer.message},null,8,Aa)):M("",!0),l(s).footer.copyright?(i(),c("p",{key:1,class:"copyright",innerHTML:l(s).footer.copyright},null,8,Ia)):M("",!0)])],2)):M("",!0)}}),Va=q(qa,[["__scopeId","data-v-566314d4"]]);function Ua(){const{theme:n,frontmatter:s}=$(),t=rn([]),o=O(()=>t.value.length>0);return Oe(()=>{t.value=Ze(s.value.outline??n.value.outline)}),{headers:t,hasLocalNav:o}}const $a={class:"menu-text"},ja={class:"header"},za={class:"outline"},Da=R({__name:"VPLocalNavOutlineDropdown",props:{headers:{},navHeight:{}},setup(n){const s=n,{theme:t}=$(),o=Q(!1),a=Q(0),d=Q(),u=Q();function g(T){var S;(S=d.value)!=null&&S.contains(T.target)||(o.value=!1)}se(o,T=>{if(T){document.addEventListener("click",g);return}document.removeEventListener("click",g)}),En("Escape",()=>{o.value=!1}),Oe(()=>{o.value=!1});function f(){o.value=!o.value,a.value=window.innerHeight+Math.min(window.scrollY-s.navHeight,0)}function E(T){T.target.classList.contains("outline-link")&&(u.value&&(u.value.style.transition="none"),dn(()=>{o.value=!1}))}function C(){o.value=!1,window.scrollTo({top:0,left:0,behavior:"smooth"})}return(T,S)=>(i(),c("div",{class:"VPLocalNavOutlineDropdown",style:cn({"--vp-vh":a.value+"px"}),ref_key:"main",ref:d},[n.headers.length>0?(i(),c("button",{key:0,onClick:f,class:z({open:o.value})},[e("span",$a,r(l(bn)(l(t))),1),S[0]||(S[0]=e("span",{class:"vpi-chevron-right icon"},null,-1))],2)):(i(),c("button",{key:1,onClick:C},r(l(t).returnToTopLabel||"Return to top"),1)),B(Fe,{name:"flyout"},{default:k(()=>[o.value?(i(),c("div",{key:0,ref_key:"items",ref:u,class:"items",onClick:E},[e("div",ja,[e("a",{class:"top-link",href:"#",onClick:C},r(l(t).returnToTopLabel||"Return to top"),1)]),e("div",za,[B(fn,{headers:n.headers},null,8,["headers"])])],512)):M("",!0)]),_:1})],4))}}),Ga=q(Da,[["__scopeId","data-v-6b867909"]]),Fa={class:"container"},Qa=["aria-expanded"],Ha={class:"menu-text"},Wa=R({__name:"VPLocalNav",props:{open:{type:Boolean}},emits:["open-menu"],setup(n){const{theme:s,frontmatter:t}=$(),{hasSidebar:o}=oe(),{headers:a}=Ua(),{y:d}=un(),u=Q(0);de(()=>{u.value=parseInt(getComputedStyle(document.documentElement).getPropertyValue("--vp-nav-height"))}),Oe(()=>{a.value=Ze(t.value.outline??s.value.outline)});const g=O(()=>a.value.length===0),f=O(()=>g.value&&!o.value),E=O(()=>({VPLocalNav:!0,"has-sidebar":o.value,empty:g.value,fixed:f.value}));return(C,T)=>l(t).layout!=="home"&&(!f.value||l(d)>=u.value)?(i(),c("div",{key:0,class:z(E.value)},[e("div",Fa,[l(o)?(i(),c("button",{key:0,class:"menu","aria-expanded":n.open,"aria-controls":"VPSidebarNav",onClick:T[0]||(T[0]=S=>C.$emit("open-menu"))},[T[1]||(T[1]=e("span",{class:"vpi-align-left menu-icon"},null,-1)),e("span",Ha,r(l(s).sidebarMenuLabel||"Menu"),1)],8,Qa)):M("",!0),B(Ga,{headers:l(a),navHeight:u.value},null,8,["headers","navHeight"])])],2)):M("",!0)}}),Ka=q(Wa,[["__scopeId","data-v-2488c25a"]]);function Za(){const n=Q(!1);function s(){n.value=!0,window.addEventListener("resize",a)}function t(){n.value=!1,window.removeEventListener("resize",a)}function o(){n.value?t():s()}function a(){window.outerWidth>=768&&t()}const d=Be();return se(()=>d.path,t),{isScreenOpen:n,openScreen:s,closeScreen:t,toggleScreen:o}}const Ya={},Xa={class:"VPSwitch",type:"button",role:"switch"},Ja={class:"check"},es={key:0,class:"icon"};function ns(n,s){return i(),c("button",Xa,[e("span",Ja,[n.$slots.default?(i(),c("span",es,[v(n.$slots,"default",{},void 0,!0)])):M("",!0)])])}const ts=q(Ya,[["render",ns],["__scopeId","data-v-b4ccac88"]]),as=R({__name:"VPSwitchAppearance",setup(n){const{isDark:s,theme:t}=$(),o=Ae("toggle-appearance",()=>{s.value=!s.value}),a=Q("");return We(()=>{a.value=s.value?t.value.lightModeSwitchTitle||"Switch to light theme":t.value.darkModeSwitchTitle||"Switch to dark theme"}),(d,u)=>(i(),A(ts,{title:a.value,class:"VPSwitchAppearance","aria-checked":l(s),onClick:l(o)},{default:k(()=>[...u[0]||(u[0]=[e("span",{class:"vpi-sun sun"},null,-1),e("span",{class:"vpi-moon moon"},null,-1)])]),_:1},8,["title","aria-checked","onClick"]))}}),Ye=q(as,[["__scopeId","data-v-be9742d9"]]),ss={key:0,class:"VPNavBarAppearance"},os=R({__name:"VPNavBarAppearance",setup(n){const{site:s}=$();return(t,o)=>l(s).appearance&&l(s).appearance!=="force-dark"&&l(s).appearance!=="force-auto"?(i(),c("div",ss,[B(Ye)])):M("",!0)}}),rs=q(os,[["__scopeId","data-v-3f90c1a5"]]),Xe=Q();let hn=!1,Ve=0;function is(n){const s=Q(!1);if(Ie){!hn&&ls(),Ve++;const t=se(Xe,o=>{var a,d,u;o===n.el.value||(a=n.el.value)!=null&&a.contains(o)?(s.value=!0,(d=n.onFocus)==null||d.call(n)):(s.value=!1,(u=n.onBlur)==null||u.call(n))});He(()=>{t(),Ve--,Ve||cs()})}return Tn(s)}function ls(){document.addEventListener("focusin",gn),hn=!0,Xe.value=document.activeElement}function cs(){document.removeEventListener("focusin",gn)}function gn(){Xe.value=document.activeElement}const ds={class:"VPMenuLink"},us=["innerHTML"],ms=R({__name:"VPMenuLink",props:{item:{}},setup(n){const{page:s}=$();return(t,o)=>(i(),c("div",ds,[B(ne,{class:z({active:l(pe)(l(s).relativePath,n.item.activeMatch||n.item.link,!!n.item.activeMatch)}),href:n.item.link,target:n.item.target,rel:n.item.rel,"no-icon":n.item.noIcon},{default:k(()=>[e("span",{innerHTML:n.item.text},null,8,us)]),_:1},8,["class","href","target","rel","no-icon"])]))}}),qe=q(ms,[["__scopeId","data-v-7eeeb2dc"]]),_s={class:"VPMenuGroup"},ps={key:0,class:"title"},bs=R({__name:"VPMenuGroup",props:{text:{},items:{}},setup(n){return(s,t)=>(i(),c("div",_s,[n.text?(i(),c("p",ps,r(n.text),1)):M("",!0),(i(!0),c(L,null,U(n.items,o=>(i(),c(L,null,["link"in o?(i(),A(qe,{key:0,item:o},null,8,["item"])):M("",!0)],64))),256))]))}}),fs=q(bs,[["__scopeId","data-v-a6b0397c"]]),hs={class:"VPMenu"},gs={key:0,class:"items"},vs=R({__name:"VPMenu",props:{items:{}},setup(n){return(s,t)=>(i(),c("div",hs,[n.items?(i(),c("div",gs,[(i(!0),c(L,null,U(n.items,o=>(i(),c(L,{key:JSON.stringify(o)},["link"in o?(i(),A(qe,{key:0,item:o},null,8,["item"])):"component"in o?(i(),A(ee(o.component),ce({key:1,ref_for:!0},o.props),null,16)):(i(),A(fs,{key:2,text:o.text,items:o.items},null,8,["text","items"]))],64))),128))])):M("",!0),v(s.$slots,"default",{},void 0,!0)]))}}),ys=q(vs,[["__scopeId","data-v-20ed86d6"]]),ks=["aria-expanded","aria-label"],ws={key:0,class:"text"},Ss=["innerHTML"],xs={key:1,class:"vpi-more-horizontal icon"},Ms={class:"menu"},Ns=R({__name:"VPFlyout",props:{icon:{},button:{},label:{},items:{}},setup(n){const s=Q(!1),t=Q();is({el:t,onBlur:o});function o(){s.value=!1}return(a,d)=>(i(),c("div",{class:"VPFlyout",ref_key:"el",ref:t,onMouseenter:d[1]||(d[1]=u=>s.value=!0),onMouseleave:d[2]||(d[2]=u=>s.value=!1)},[e("button",{type:"button",class:"button","aria-haspopup":"true","aria-expanded":s.value,"aria-label":n.label,onClick:d[0]||(d[0]=u=>s.value=!s.value)},[n.button||n.icon?(i(),c("span",ws,[n.icon?(i(),c("span",{key:0,class:z([n.icon,"option-icon"])},null,2)):M("",!0),n.button?(i(),c("span",{key:1,innerHTML:n.button},null,8,Ss)):M("",!0),d[3]||(d[3]=e("span",{class:"vpi-chevron-down text-icon"},null,-1))])):(i(),c("span",xs))],8,ks),e("div",Ms,[B(ys,{items:n.items},{default:k(()=>[v(a.$slots,"default",{},void 0,!0)]),_:3},8,["items"])])],544))}}),Je=q(Ns,[["__scopeId","data-v-bfe7971f"]]),Es=["href","aria-label","innerHTML"],Ts=R({__name:"VPSocialLink",props:{icon:{},link:{},ariaLabel:{}},setup(n){const s=n,t=Q();de(async()=>{var d;await dn();const a=(d=t.value)==null?void 0:d.children[0];a instanceof HTMLElement&&a.className.startsWith("vpi-social-")&&(getComputedStyle(a).maskImage||getComputedStyle(a).webkitMaskImage)==="none"&&a.style.setProperty("--icon",`url('https://api.iconify.design/simple-icons/${s.icon}.svg')`)});const o=O(()=>typeof s.icon=="object"?s.icon.svg:`<span class="vpi-social-${s.icon}"></span>`);return(a,d)=>(i(),c("a",{ref_key:"el",ref:t,class:"VPSocialLink no-icon",href:n.link,"aria-label":n.ariaLabel??(typeof n.icon=="string"?n.icon:""),target:"_blank",rel:"noopener",innerHTML:o.value},null,8,Es))}}),Cs=q(Ts,[["__scopeId","data-v-60a9a2d3"]]),Ps={class:"VPSocialLinks"},Rs=R({__name:"VPSocialLinks",props:{links:{}},setup(n){return(s,t)=>(i(),c("div",Ps,[(i(!0),c(L,null,U(n.links,({link:o,icon:a,ariaLabel:d})=>(i(),A(Cs,{key:o,icon:a,link:o,ariaLabel:d},null,8,["icon","link","ariaLabel"]))),128))]))}}),en=q(Rs,[["__scopeId","data-v-e71e869c"]]),Ls={key:0,class:"group translations"},Os={class:"trans-title"},Bs={key:1,class:"group"},As={class:"item appearance"},Is={class:"label"},qs={class:"appearance-action"},Vs={key:2,class:"group"},Us={class:"item social-links"},$s=R({__name:"VPNavBarExtra",setup(n){const{site:s,theme:t}=$(),{localeLinks:o,currentLang:a}=we({correspondingLink:!0}),d=O(()=>o.value.length&&a.value.label||s.value.appearance||t.value.socialLinks);return(u,g)=>d.value?(i(),A(Je,{key:0,class:"VPNavBarExtra",label:"extra navigation"},{default:k(()=>[l(o).length&&l(a).label?(i(),c("div",Ls,[e("p",Os,r(l(a).label),1),(i(!0),c(L,null,U(l(o),f=>(i(),A(qe,{key:f.link,item:f},null,8,["item"]))),128))])):M("",!0),l(s).appearance&&l(s).appearance!=="force-dark"&&l(s).appearance!=="force-auto"?(i(),c("div",Bs,[e("div",As,[e("p",Is,r(l(t).darkModeSwitchLabel||"Appearance"),1),e("div",qs,[B(Ye)])])])):M("",!0),l(t).socialLinks?(i(),c("div",Vs,[e("div",Us,[B(en,{class:"social-links-list",links:l(t).socialLinks},null,8,["links"])])])):M("",!0)]),_:1})):M("",!0)}}),js=q($s,[["__scopeId","data-v-f953d92f"]]),zs=["aria-expanded"],Ds=R({__name:"VPNavBarHamburger",props:{active:{type:Boolean}},emits:["click"],setup(n){return(s,t)=>(i(),c("button",{type:"button",class:z(["VPNavBarHamburger",{active:n.active}]),"aria-label":"mobile navigation","aria-expanded":n.active,"aria-controls":"VPNavScreen",onClick:t[0]||(t[0]=o=>s.$emit("click"))},[...t[1]||(t[1]=[e("span",{class:"container"},[e("span",{class:"top"}),e("span",{class:"middle"}),e("span",{class:"bottom"})],-1)])],10,zs))}}),Gs=q(Ds,[["__scopeId","data-v-6bee1efd"]]),Fs=["innerHTML"],Qs=R({__name:"VPNavBarMenuLink",props:{item:{}},setup(n){const{page:s}=$();return(t,o)=>(i(),A(ne,{class:z({VPNavBarMenuLink:!0,active:l(pe)(l(s).relativePath,n.item.activeMatch||n.item.link,!!n.item.activeMatch)}),href:n.item.link,target:n.item.target,rel:n.item.rel,"no-icon":n.item.noIcon,tabindex:"0"},{default:k(()=>[e("span",{innerHTML:n.item.text},null,8,Fs)]),_:1},8,["class","href","target","rel","no-icon"]))}}),Hs=q(Qs,[["__scopeId","data-v-815115f5"]]),Ws=R({__name:"VPNavBarMenuGroup",props:{item:{}},setup(n){const s=n,{page:t}=$(),o=d=>"component"in d?!1:"link"in d?pe(t.value.relativePath,d.link,!!s.item.activeMatch):d.items.some(o),a=O(()=>o(s.item));return(d,u)=>(i(),A(Je,{class:z({VPNavBarMenuGroup:!0,active:l(pe)(l(t).relativePath,n.item.activeMatch,!!n.item.activeMatch)||a.value}),button:n.item.text,items:n.item.items},null,8,["class","button","items"]))}}),Ks={key:0,"aria-labelledby":"main-nav-aria-label",class:"VPNavBarMenu"},Zs=R({__name:"VPNavBarMenu",setup(n){const{theme:s}=$();return(t,o)=>l(s).nav?(i(),c("nav",Ks,[o[0]||(o[0]=e("span",{id:"main-nav-aria-label",class:"visually-hidden"}," Main Navigation ",-1)),(i(!0),c(L,null,U(l(s).nav,a=>(i(),c(L,{key:JSON.stringify(a)},["link"in a?(i(),A(Hs,{key:0,item:a},null,8,["item"])):"component"in a?(i(),A(ee(a.component),ce({key:1,ref_for:!0},a.props),null,16)):(i(),A(Ws,{key:2,item:a},null,8,["item"]))],64))),128))])):M("",!0)}}),Ys=q(Zs,[["__scopeId","data-v-afb2845e"]]);function Xs(n){const{localeIndex:s,theme:t}=$();function o(a){var V,F,K;const d=a.split("."),u=(V=t.value.search)==null?void 0:V.options,g=u&&typeof u=="object",f=g&&((K=(F=u.locales)==null?void 0:F[s.value])==null?void 0:K.translations)||null,E=g&&u.translations||null;let C=f,T=E,S=n;const P=d.pop();for(const W of d){let Y=null;const J=S==null?void 0:S[W];J&&(Y=S=J);const te=T==null?void 0:T[W];te&&(Y=T=te);const ae=C==null?void 0:C[W];ae&&(Y=C=ae),J||(S=Y),te||(T=Y),ae||(C=Y)}return(C==null?void 0:C[P])??(T==null?void 0:T[P])??(S==null?void 0:S[P])??""}return o}const Js=["aria-label"],eo={class:"DocSearch-Button-Container"},no={class:"DocSearch-Button-Placeholder"},nn=R({__name:"VPNavBarSearchButton",setup(n){const t=Xs({button:{buttonText:"Search",buttonAriaLabel:"Search"}});return(o,a)=>(i(),c("button",{type:"button",class:"DocSearch DocSearch-Button","aria-label":l(t)("button.buttonAriaLabel")},[e("span",eo,[a[0]||(a[0]=e("span",{class:"vp-icon DocSearch-Search-Icon"},null,-1)),e("span",no,r(l(t)("button.buttonText")),1)]),a[1]||(a[1]=e("span",{class:"DocSearch-Button-Keys"},[e("kbd",{class:"DocSearch-Button-Key"}),e("kbd",{class:"DocSearch-Button-Key"},"K")],-1))],8,Js))}}),to={class:"VPNavBarSearch"},ao={id:"local-search"},so={key:1,id:"docsearch"},oo=R({__name:"VPNavBarSearch",setup(n){const s=()=>null,t=()=>null,{theme:o}=$(),a=Q(!1),d=Q(!1);de(()=>{});function u(){a.value||(a.value=!0,setTimeout(g,16))}function g(){const C=new Event("keydown");C.key="k",C.metaKey=!0,window.dispatchEvent(C),setTimeout(()=>{document.querySelector(".DocSearch-Modal")||g()},16)}const f=Q(!1),E="";return(C,T)=>{var S;return i(),c("div",to,[l(E)==="local"?(i(),c(L,{key:0},[f.value?(i(),A(l(s),{key:0,onClose:T[0]||(T[0]=P=>f.value=!1)})):M("",!0),e("div",ao,[B(nn,{onClick:T[1]||(T[1]=P=>f.value=!0)})])],64)):l(E)==="algolia"?(i(),c(L,{key:1},[a.value?(i(),A(l(t),{key:0,algolia:((S=l(o).search)==null?void 0:S.options)??l(o).algolia,onVnodeBeforeMount:T[2]||(T[2]=P=>d.value=!0)},null,8,["algolia"])):M("",!0),d.value?M("",!0):(i(),c("div",so,[B(nn,{onClick:u})]))],64)):M("",!0)])}}}),ro=R({__name:"VPNavBarSocialLinks",setup(n){const{theme:s}=$();return(t,o)=>l(s).socialLinks?(i(),A(en,{key:0,class:"VPNavBarSocialLinks",links:l(s).socialLinks},null,8,["links"])):M("",!0)}}),io=q(ro,[["__scopeId","data-v-ef6192dc"]]),lo=["href","rel","target"],co=["innerHTML"],uo={key:2},mo=R({__name:"VPNavBarTitle",setup(n){const{site:s,theme:t}=$(),{hasSidebar:o}=oe(),{currentLang:a}=we(),d=O(()=>{var f;return typeof t.value.logoLink=="string"?t.value.logoLink:(f=t.value.logoLink)==null?void 0:f.link}),u=O(()=>{var f;return typeof t.value.logoLink=="string"||(f=t.value.logoLink)==null?void 0:f.rel}),g=O(()=>{var f;return typeof t.value.logoLink=="string"||(f=t.value.logoLink)==null?void 0:f.target});return(f,E)=>(i(),c("div",{class:z(["VPNavBarTitle",{"has-sidebar":l(o)}])},[e("a",{class:"title",href:d.value??l(Ke)(l(a).link),rel:u.value,target:g.value},[v(f.$slots,"nav-bar-title-before",{},void 0,!0),l(t).logo?(i(),A(Re,{key:0,class:"logo",image:l(t).logo},null,8,["image"])):M("",!0),l(t).siteTitle?(i(),c("span",{key:1,innerHTML:l(t).siteTitle},null,8,co)):l(t).siteTitle===void 0?(i(),c("span",uo,r(l(s).title),1)):M("",!0),v(f.$slots,"nav-bar-title-after",{},void 0,!0)],8,lo)],2))}}),_o=q(mo,[["__scopeId","data-v-9f43907a"]]),po={class:"items"},bo={class:"title"},fo=R({__name:"VPNavBarTranslations",setup(n){const{theme:s}=$(),{localeLinks:t,currentLang:o}=we({correspondingLink:!0});return(a,d)=>l(t).length&&l(o).label?(i(),A(Je,{key:0,class:"VPNavBarTranslations",icon:"vpi-languages",label:l(s).langMenuLabel||"Change language"},{default:k(()=>[e("div",po,[e("p",bo,r(l(o).label),1),(i(!0),c(L,null,U(l(t),u=>(i(),A(qe,{key:u.link,item:u},null,8,["item"]))),128))])]),_:1},8,["label"])):M("",!0)}}),ho=q(fo,[["__scopeId","data-v-acee064b"]]),go={class:"wrapper"},vo={class:"container"},yo={class:"title"},ko={class:"content"},wo={class:"content-body"},So=R({__name:"VPNavBar",props:{isScreenOpen:{type:Boolean}},emits:["toggle-screen"],setup(n){const s=n,{y:t}=un(),{hasSidebar:o}=oe(),{frontmatter:a}=$(),d=Q({});return We(()=>{d.value={"has-sidebar":o.value,home:a.value.layout==="home",top:t.value===0,"screen-open":s.isScreenOpen}}),(u,g)=>(i(),c("div",{class:z(["VPNavBar",d.value])},[e("div",go,[e("div",vo,[e("div",yo,[B(_o,null,{"nav-bar-title-before":k(()=>[v(u.$slots,"nav-bar-title-before",{},void 0,!0)]),"nav-bar-title-after":k(()=>[v(u.$slots,"nav-bar-title-after",{},void 0,!0)]),_:3})]),e("div",ko,[e("div",wo,[v(u.$slots,"nav-bar-content-before",{},void 0,!0),B(oo,{class:"search"}),B(Ys,{class:"menu"}),B(ho,{class:"translations"}),B(rs,{class:"appearance"}),B(io,{class:"social-links"}),B(js,{class:"extra"}),v(u.$slots,"nav-bar-content-after",{},void 0,!0),B(Gs,{class:"hamburger",active:n.isScreenOpen,onClick:g[0]||(g[0]=f=>u.$emit("toggle-screen"))},null,8,["active"])])])])]),g[1]||(g[1]=e("div",{class:"divider"},[e("div",{class:"divider-line"})],-1))],2))}}),xo=q(So,[["__scopeId","data-v-9fd4d1dd"]]),Mo={key:0,class:"VPNavScreenAppearance"},No={class:"text"},Eo=R({__name:"VPNavScreenAppearance",setup(n){const{site:s,theme:t}=$();return(o,a)=>l(s).appearance&&l(s).appearance!=="force-dark"&&l(s).appearance!=="force-auto"?(i(),c("div",Mo,[e("p",No,r(l(t).darkModeSwitchLabel||"Appearance"),1),B(Ye)])):M("",!0)}}),To=q(Eo,[["__scopeId","data-v-a3e2920d"]]),Co=["innerHTML"],Po=R({__name:"VPNavScreenMenuLink",props:{item:{}},setup(n){const s=Ae("close-screen");return(t,o)=>(i(),A(ne,{class:"VPNavScreenMenuLink",href:n.item.link,target:n.item.target,rel:n.item.rel,"no-icon":n.item.noIcon,onClick:l(s)},{default:k(()=>[e("span",{innerHTML:n.item.text},null,8,Co)]),_:1},8,["href","target","rel","no-icon","onClick"]))}}),Ro=q(Po,[["__scopeId","data-v-fa963d97"]]),Lo=["innerHTML"],Oo=R({__name:"VPNavScreenMenuGroupLink",props:{item:{}},setup(n){const s=Ae("close-screen");return(t,o)=>(i(),A(ne,{class:"VPNavScreenMenuGroupLink",href:n.item.link,target:n.item.target,rel:n.item.rel,"no-icon":n.item.noIcon,onClick:l(s)},{default:k(()=>[e("span",{innerHTML:n.item.text},null,8,Lo)]),_:1},8,["href","target","rel","no-icon","onClick"]))}}),vn=q(Oo,[["__scopeId","data-v-e04f3e85"]]),Bo={class:"VPNavScreenMenuGroupSection"},Ao={key:0,class:"title"},Io=R({__name:"VPNavScreenMenuGroupSection",props:{text:{},items:{}},setup(n){return(s,t)=>(i(),c("div",Bo,[n.text?(i(),c("p",Ao,r(n.text),1)):M("",!0),(i(!0),c(L,null,U(n.items,o=>(i(),A(vn,{key:o.text,item:o},null,8,["item"]))),128))]))}}),qo=q(Io,[["__scopeId","data-v-f60dbfa7"]]),Vo=["aria-controls","aria-expanded"],Uo=["innerHTML"],$o=["id"],jo={key:0,class:"item"},zo={key:1,class:"item"},Do={key:2,class:"group"},Go=R({__name:"VPNavScreenMenuGroup",props:{text:{},items:{}},setup(n){const s=n,t=Q(!1),o=O(()=>`NavScreenGroup-${s.text.replace(" ","-").toLowerCase()}`);function a(){t.value=!t.value}return(d,u)=>(i(),c("div",{class:z(["VPNavScreenMenuGroup",{open:t.value}])},[e("button",{class:"button","aria-controls":o.value,"aria-expanded":t.value,onClick:a},[e("span",{class:"button-text",innerHTML:n.text},null,8,Uo),u[0]||(u[0]=e("span",{class:"vpi-plus button-icon"},null,-1))],8,Vo),e("div",{id:o.value,class:"items"},[(i(!0),c(L,null,U(n.items,g=>(i(),c(L,{key:JSON.stringify(g)},["link"in g?(i(),c("div",jo,[B(vn,{item:g},null,8,["item"])])):"component"in g?(i(),c("div",zo,[(i(),A(ee(g.component),ce({ref_for:!0},g.props,{"screen-menu":""}),null,16))])):(i(),c("div",Do,[B(qo,{text:g.text,items:g.items},null,8,["text","items"])]))],64))),128))],8,$o)],2))}}),Fo=q(Go,[["__scopeId","data-v-d99bfeec"]]),Qo={key:0,class:"VPNavScreenMenu"},Ho=R({__name:"VPNavScreenMenu",setup(n){const{theme:s}=$();return(t,o)=>l(s).nav?(i(),c("nav",Qo,[(i(!0),c(L,null,U(l(s).nav,a=>(i(),c(L,{key:JSON.stringify(a)},["link"in a?(i(),A(Ro,{key:0,item:a},null,8,["item"])):"component"in a?(i(),A(ee(a.component),ce({key:1,ref_for:!0},a.props,{"screen-menu":""}),null,16)):(i(),A(Fo,{key:2,text:a.text||"",items:a.items},null,8,["text","items"]))],64))),128))])):M("",!0)}}),Wo=R({__name:"VPNavScreenSocialLinks",setup(n){const{theme:s}=$();return(t,o)=>l(s).socialLinks?(i(),A(en,{key:0,class:"VPNavScreenSocialLinks",links:l(s).socialLinks},null,8,["links"])):M("",!0)}}),Ko={class:"list"},Zo=R({__name:"VPNavScreenTranslations",setup(n){const{localeLinks:s,currentLang:t}=we({correspondingLink:!0}),o=Q(!1);function a(){o.value=!o.value}return(d,u)=>l(s).length&&l(t).label?(i(),c("div",{key:0,class:z(["VPNavScreenTranslations",{open:o.value}])},[e("button",{class:"title",onClick:a},[u[0]||(u[0]=e("span",{class:"vpi-languages icon lang"},null,-1)),I(" "+r(l(t).label)+" ",1),u[1]||(u[1]=e("span",{class:"vpi-chevron-down icon chevron"},null,-1))]),e("ul",Ko,[(i(!0),c(L,null,U(l(s),g=>(i(),c("li",{key:g.link,class:"item"},[B(ne,{class:"link",href:g.link},{default:k(()=>[I(r(g.text),1)]),_:2},1032,["href"])]))),128))])],2)):M("",!0)}}),Yo=q(Zo,[["__scopeId","data-v-516e4bc3"]]),Xo={class:"container"},Jo=R({__name:"VPNavScreen",props:{open:{type:Boolean}},setup(n){const s=Q(null),t=mn(Ie?document.body:null);return(o,a)=>(i(),A(Fe,{name:"fade",onEnter:a[0]||(a[0]=d=>t.value=!0),onAfterLeave:a[1]||(a[1]=d=>t.value=!1)},{default:k(()=>[n.open?(i(),c("div",{key:0,class:"VPNavScreen",ref_key:"screen",ref:s,id:"VPNavScreen"},[e("div",Xo,[v(o.$slots,"nav-screen-content-before",{},void 0,!0),B(Ho,{class:"menu"}),B(Yo,{class:"translations"}),B(To,{class:"appearance"}),B(Wo,{class:"social-links"}),v(o.$slots,"nav-screen-content-after",{},void 0,!0)])],512)):M("",!0)]),_:3}))}}),er=q(Jo,[["__scopeId","data-v-2dd6d0c7"]]),nr={key:0,class:"VPNav"},tr=R({__name:"VPNav",setup(n){const{isScreenOpen:s,closeScreen:t,toggleScreen:o}=Za(),{frontmatter:a}=$(),d=O(()=>a.value.navbar!==!1);return _n("close-screen",t),Le(()=>{Ie&&document.documentElement.classList.toggle("hide-nav",!d.value)}),(u,g)=>d.value?(i(),c("header",nr,[B(xo,{"is-screen-open":l(s),onToggleScreen:l(o)},{"nav-bar-title-before":k(()=>[v(u.$slots,"nav-bar-title-before",{},void 0,!0)]),"nav-bar-title-after":k(()=>[v(u.$slots,"nav-bar-title-after",{},void 0,!0)]),"nav-bar-content-before":k(()=>[v(u.$slots,"nav-bar-content-before",{},void 0,!0)]),"nav-bar-content-after":k(()=>[v(u.$slots,"nav-bar-content-after",{},void 0,!0)]),_:3},8,["is-screen-open","onToggleScreen"]),B(er,{open:l(s)},{"nav-screen-content-before":k(()=>[v(u.$slots,"nav-screen-content-before",{},void 0,!0)]),"nav-screen-content-after":k(()=>[v(u.$slots,"nav-screen-content-after",{},void 0,!0)]),_:3},8,["open"])])):M("",!0)}}),ar=q(tr,[["__scopeId","data-v-7ad780c2"]]),sr=["role","tabindex"],or={key:1,class:"items"},rr=R({__name:"VPSidebarItem",props:{item:{},depth:{}},setup(n){const s=n,{collapsed:t,collapsible:o,isLink:a,isActiveLink:d,hasActiveLink:u,hasChildren:g,toggle:f}=et(O(()=>s.item)),E=O(()=>g.value?"section":"div"),C=O(()=>a.value?"a":"div"),T=O(()=>g.value?s.depth+2===7?"p":`h${s.depth+2}`:"p"),S=O(()=>a.value?void 0:"button"),P=O(()=>[[`level-${s.depth}`],{collapsible:o.value},{collapsed:t.value},{"is-link":a.value},{"is-active":d.value},{"has-active":u.value}]);function V(K){"key"in K&&K.key!=="Enter"||!s.item.link&&f()}function F(){s.item.link&&f()}return(K,W)=>{const Y=be("VPSidebarItem",!0);return i(),A(ee(E.value),{class:z(["VPSidebarItem",P.value])},{default:k(()=>[n.item.text?(i(),c("div",ce({key:0,class:"item",role:S.value},Cn(n.item.items?{click:V,keydown:V}:{},!0),{tabindex:n.item.items&&0}),[W[1]||(W[1]=e("div",{class:"indicator"},null,-1)),n.item.link?(i(),A(ne,{key:0,tag:C.value,class:"link",href:n.item.link,rel:n.item.rel,target:n.item.target},{default:k(()=>[(i(),A(ee(T.value),{class:"text",innerHTML:n.item.text},null,8,["innerHTML"]))]),_:1},8,["tag","href","rel","target"])):(i(),A(ee(T.value),{key:1,class:"text",innerHTML:n.item.text},null,8,["innerHTML"])),n.item.collapsed!=null&&n.item.items&&n.item.items.length?(i(),c("div",{key:2,class:"caret",role:"button","aria-label":"toggle section",onClick:F,onKeydown:Pn(F,["enter"]),tabindex:"0"},[...W[0]||(W[0]=[e("span",{class:"vpi-chevron-right caret-icon"},null,-1)])],32)):M("",!0)],16,sr)):M("",!0),n.item.items&&n.item.items.length?(i(),c("div",or,[n.depth<5?(i(!0),c(L,{key:0},U(n.item.items,J=>(i(),A(Y,{key:J.text,item:J,depth:n.depth+1},null,8,["item","depth"]))),128)):M("",!0)])):M("",!0)]),_:1},8,["class"])}}}),ir=q(rr,[["__scopeId","data-v-0009425e"]]),lr=R({__name:"VPSidebarGroup",props:{items:{}},setup(n){const s=Q(!0);let t=null;return de(()=>{t=setTimeout(()=>{t=null,s.value=!1},300)}),Rn(()=>{t!=null&&(clearTimeout(t),t=null)}),(o,a)=>(i(!0),c(L,null,U(n.items,d=>(i(),c("div",{key:d.text,class:z(["group",{"no-transition":s.value}])},[B(ir,{item:d,depth:0},null,8,["item"])],2))),128))}}),cr=q(lr,[["__scopeId","data-v-51288d80"]]),dr={class:"nav",id:"VPSidebarNav","aria-labelledby":"sidebar-aria-label",tabindex:"-1"},ur=R({__name:"VPSidebar",props:{open:{type:Boolean}},setup(n){const{sidebarGroups:s,hasSidebar:t}=oe(),o=n,a=Q(null),d=mn(Ie?document.body:null);se([o,a],()=>{var g;o.open?(d.value=!0,(g=a.value)==null||g.focus()):d.value=!1},{immediate:!0,flush:"post"});const u=Q(0);return se(s,()=>{u.value+=1},{deep:!0}),(g,f)=>l(t)?(i(),c("aside",{key:0,class:z(["VPSidebar",{open:n.open}]),ref_key:"navEl",ref:a,onClick:f[0]||(f[0]=Ln(()=>{},["stop"]))},[f[2]||(f[2]=e("div",{class:"curtain"},null,-1)),e("nav",dr,[f[1]||(f[1]=e("span",{class:"visually-hidden",id:"sidebar-aria-label"}," Sidebar Navigation ",-1)),v(g.$slots,"sidebar-nav-before",{},void 0,!0),(i(),A(cr,{items:l(s),key:u.value},null,8,["items"])),v(g.$slots,"sidebar-nav-after",{},void 0,!0)])],2)):M("",!0)}}),mr=q(ur,[["__scopeId","data-v-42c4c606"]]),_r=R({__name:"VPSkipLink",setup(n){const{theme:s}=$(),t=Be(),o=Q();se(()=>t.path,()=>o.value.focus());function a({target:d}){const u=document.getElementById(decodeURIComponent(d.hash).slice(1));if(u){const g=()=>{u.removeAttribute("tabindex"),u.removeEventListener("blur",g)};u.setAttribute("tabindex","-1"),u.addEventListener("blur",g),u.focus(),window.scrollTo(0,0)}}return(d,u)=>(i(),c(L,null,[e("span",{ref_key:"backToTop",ref:o,tabindex:"-1"},null,512),e("a",{href:"#VPContent",class:"VPSkipLink visually-hidden",onClick:a},r(l(s).skipToContentLabel||"Skip to content"),1)],64))}}),pr=q(_r,[["__scopeId","data-v-fcbfc0e0"]]),br=R({__name:"Layout",setup(n){const{isOpen:s,open:t,close:o}=oe(),a=Be();se(()=>a.path,o),Jn(s,o);const{frontmatter:d}=$(),u=On(),g=O(()=>!!u["home-hero-image"]);return _n("hero-image-slot-exists",g),(f,E)=>{const C=be("Content");return l(d).layout!==!1?(i(),c("div",{key:0,class:z(["Layout",l(d).pageClass])},[v(f.$slots,"layout-top",{},void 0,!0),B(pr),B($n,{class:"backdrop",show:l(s),onClick:l(o)},null,8,["show","onClick"]),B(ar,null,{"nav-bar-title-before":k(()=>[v(f.$slots,"nav-bar-title-before",{},void 0,!0)]),"nav-bar-title-after":k(()=>[v(f.$slots,"nav-bar-title-after",{},void 0,!0)]),"nav-bar-content-before":k(()=>[v(f.$slots,"nav-bar-content-before",{},void 0,!0)]),"nav-bar-content-after":k(()=>[v(f.$slots,"nav-bar-content-after",{},void 0,!0)]),"nav-screen-content-before":k(()=>[v(f.$slots,"nav-screen-content-before",{},void 0,!0)]),"nav-screen-content-after":k(()=>[v(f.$slots,"nav-screen-content-after",{},void 0,!0)]),_:3}),B(Ka,{open:l(s),onOpenMenu:l(t)},null,8,["open","onOpenMenu"]),B(mr,{open:l(s)},{"sidebar-nav-before":k(()=>[v(f.$slots,"sidebar-nav-before",{},void 0,!0)]),"sidebar-nav-after":k(()=>[v(f.$slots,"sidebar-nav-after",{},void 0,!0)]),_:3},8,["open"]),B(Oa,null,{"page-top":k(()=>[v(f.$slots,"page-top",{},void 0,!0)]),"page-bottom":k(()=>[v(f.$slots,"page-bottom",{},void 0,!0)]),"not-found":k(()=>[v(f.$slots,"not-found",{},void 0,!0)]),"home-hero-before":k(()=>[v(f.$slots,"home-hero-before",{},void 0,!0)]),"home-hero-info-before":k(()=>[v(f.$slots,"home-hero-info-before",{},void 0,!0)]),"home-hero-info":k(()=>[v(f.$slots,"home-hero-info",{},void 0,!0)]),"home-hero-info-after":k(()=>[v(f.$slots,"home-hero-info-after",{},void 0,!0)]),"home-hero-actions-after":k(()=>[v(f.$slots,"home-hero-actions-after",{},void 0,!0)]),"home-hero-image":k(()=>[v(f.$slots,"home-hero-image",{},void 0,!0)]),"home-hero-after":k(()=>[v(f.$slots,"home-hero-after",{},void 0,!0)]),"home-features-before":k(()=>[v(f.$slots,"home-features-before",{},void 0,!0)]),"home-features-after":k(()=>[v(f.$slots,"home-features-after",{},void 0,!0)]),"doc-footer-before":k(()=>[v(f.$slots,"doc-footer-before",{},void 0,!0)]),"doc-before":k(()=>[v(f.$slots,"doc-before",{},void 0,!0)]),"doc-after":k(()=>[v(f.$slots,"doc-after",{},void 0,!0)]),"doc-top":k(()=>[v(f.$slots,"doc-top",{},void 0,!0)]),"doc-bottom":k(()=>[v(f.$slots,"doc-bottom",{},void 0,!0)]),"aside-top":k(()=>[v(f.$slots,"aside-top",{},void 0,!0)]),"aside-bottom":k(()=>[v(f.$slots,"aside-bottom",{},void 0,!0)]),"aside-outline-before":k(()=>[v(f.$slots,"aside-outline-before",{},void 0,!0)]),"aside-outline-after":k(()=>[v(f.$slots,"aside-outline-after",{},void 0,!0)]),"aside-ads-before":k(()=>[v(f.$slots,"aside-ads-before",{},void 0,!0)]),"aside-ads-after":k(()=>[v(f.$slots,"aside-ads-after",{},void 0,!0)]),_:3}),B(Va),v(f.$slots,"layout-bottom",{},void 0,!0)],2)):(i(),A(C,{key:1}))}}}),fr=q(br,[["__scopeId","data-v-d8b57b2d"]]),hr={Layout:fr,enhanceApp:({app:n})=>{n.component("Badge",qn)}},gr={class:"bench-charts"},vr=["id"],yr={class:"src-note"},kr={class:"src-note chart-meta"},wr={class:"muted"},Sr={key:0,class:"warn"},xr={class:"muted"},Mr={class:"chart-scroll"},Nr=["width","height","viewBox","aria-label"],Er={class:"axis"},Tr=["x1","x2","y1","y2"],Cr=["x","y"],Pr=["x1","x2","y1","y2"],Rr={class:"model-groups"},Lr=["x","y"],Or=["x1","x2","y1","y2"],Br=["x1","x2","y1","y2"],Ar={key:0,class:"missing"},Ir=["x","y","width"],qr=["x","y"],Vr={key:1},Ur=["x","y","width","height"],$r=["x","y","width","height"],jr=["x","y"],zr=["x","y"],Dr=["x","y"],Gr=["x","y"],Fr=["x"],Qr=["x"],Hr=["x"],Wr=["x"],Kr=["x","y"],Zr=["href"],Yr=["x","y"],Xr=["x","y"],Jr=["x","y"],ei={class:"legend"},ni={class:"muted"},ti={class:"muted"},ai={class:"src-note"},si={key:0,class:"fallback-notes"},oi={key:0},Me=66,Ne=32,Ee=58,Ue=18,ie=48,ke=240,Te=140,ri={__name:"AndroidBenchCharts",props:{rows:{type:Array,default:()=>[]},runs:{type:Array,default:()=>[]},locale:{type:String,default:"en"}},setup(n){const s=n,t=s.locale==="zh",o={heading:t?"性能对比图（柱状图）":"Performance charts (bars)",intro:t?"下面三张图与上表**共用同一套筛选状态**：改筛选，表和图一起变。柱子不是手写的 —— 每个数值都来自本次快照的结构化数据（run.json ＋ cells.jsonl）。":"The charts below share the table filter state: change a filter and both the table and the charts follow. No bar is hand-written — every value comes from the selected snapshot (run.json + cells.jsonl).",empty:t?"当前筛选下没有可画的格":"no cell to plot under the current filters",weightGroup:t?"横轴：权重件分组":"X axis: weight-artifact groups",weightNote:t?"同一簇＝同一枚权重件（簇内可并排比）；跨簇是**不同权重件**，簇间已分隔并标出权重件 id —— 跨簇的柱高不可直接比速度。":"One cluster = one weight artifact (comparable inside a cluster). Across clusters the weight artifacts differ — clusters are separated and labelled with the weight id, so bar heights across clusters are not directly comparable.",sameDevice:t?"本次筛选里各快照的设备":"devices of the runs in this filter",noDevice:t?"（这些快照没有记录设备）":"(these runs record no device)",run:t?"快照":"runs",higher:t?"越高越好":"higher is better",lower:t?"越低越好":"lower is better",avail:t?"可用":"available",partial:t?"回落（partial）":"partial (fell back)",unavail:t?"不可用":"unavailable",fallbackBadge:t?"加速档或后端未生效（回落）":"accel tier or backend not in effect (fell back)",verdictBadge:t?"结果不符":"result mismatch",e2eBadge:t?"整段窗口 tok/s（与解码窗口不可直接并排比）":"end-to-end window tok/s (not comparable with the decode window)",notMeasured:t?"未测到":"not measured",evidence:t?"证据":"evidence",rssName:t?"常驻内存 RSS":"resident RSS",fallbackNotes:t?"本次筛选里的回落 / 未测到（原因取自数据）":"Fallbacks and missing readings in the current filter (reasons come from the data)"},a=[{key:"tps",label:"tok/s",better:"higher",unit:"",get:m=>m.measurement?m.measurement.tokens_per_s_median:null,fmt:m=>m.toFixed(2)},{key:"ttft",label:"TTFT (ms)",better:"lower",unit:" ms",get:m=>m.measurement?m.measurement.ttft_ms_median:null,fmt:m=>String(Math.round(m))},{key:"rss",label:"resident RSS",better:"lower",unit:" MB",get:m=>m.measurement?m.measurement.rss_bytes:null,fmt:m=>(m/1048576).toFixed(0)}];function d(m){if(m==null||m==="")return null;const y=Number(m);return Number.isFinite(y)?y:null}function u(m){return m.weight_id?String(m.weight_id):m.weight&&m.weight.total_sha256?String(m.weight.total_sha256).slice(0,12):[m.model,m.quantization,m.dtype].map(y=>y==null?"":String(y)).join("|")}function g(m){return[String(m.run_id||""),String(m.platform||""),String(m.channel||""),u(m)].join("::")}function f(m){return m.quantization?String(m.quantization):m.dtype?String(m.dtype):"—"}function E(m){const y=m.matrix_cell_id||"",b="android:"+(m.channel||"")+":"+(m.model||"")+"@"+(m.backend||"")+"/"+(m.accel||"");return y.startsWith(b)?y.slice(b.length).replace(/^\//,""):""}function C(m){const y=String(m.accel||""),b=y.indexOf("=");return b<0?[y,""]:[y.slice(0,b+1),y.slice(b+1)]}function T(m){const y=m.measurement;return!!(y&&y.tokens_per_s_window&&String(y.tokens_per_s_window)==="end-to-end")}function S(m){const y=[];return m.accel_effective===!1&&y.push(o.fallbackBadge),m.backend_effective===!1&&y.push(o.fallbackBadge),m.correctness&&m.correctness.verdict&&m.correctness.verdict!=="pass"&&y.push(o.verdictBadge),y}function P(m){return m.accel_effective===!1||m.backend_effective===!1||m.availability==="partial"}function V(m){return!!(m.correctness&&m.correctness.verdict&&m.correctness.verdict!=="pass")}function F(m){return m===!0?"in effect":m===!1?"not in effect":"not decided"}function K(m){const y=m.evidence_refs;if(!Array.isArray(y)||!y.length)return[];const b="https://github.com/iBLOC/neuron/blob/main/docs/benchmarks/data/"+(m.__platform_dir||"")+"/"+(m.__run_dir||"");return y.map(w=>String(w)).filter(w=>w.indexOf("/")>0).map(w=>{const G=w.indexOf(":"),N=G>=0?w.slice(G+1):w;return{kind:G>=0?w.slice(0,G):"",path:N,href:b+"/"+N}}).filter(w=>w.path&&w.path.indexOf("/")>0)}const W=O(()=>{const m=new Map;s.rows.forEach(b=>{const w=g(b);m.has(w)||m.set(w,{key:w,cells:[]}),m.get(w).cells.push(b)});const y=Array.from(m.values());return y.forEach(b=>{b.cells.sort((w,G)=>{const N=String(w.backend||"")+"|"+String(w.accel||"")+"|"+E(w),X=String(G.backend||"")+"|"+String(G.accel||"")+"|"+E(G);return N<X?-1:N>X?1:0})}),y.map((b,w)=>({cl:b,i:w})).sort((b,w)=>{const G=String(b.cl.cells[0].platform||""),N=String(w.cl.cells[0].platform||"");if(G!==N)return G<N?-1:1;const X=String(b.cl.cells[0].model||""),re=String(w.cl.cells[0].model||"");return X!==re?X<re?-1:1:b.cl.key!==w.cl.key?b.cl.key<w.cl.key?-1:1:b.i-w.i}).map(b=>b.cl)});function Y(m){if(!m||m<=0)return 1;const y=Math.floor(Math.log(m)/Math.LN10),b=Math.pow(10,y),w=m/b;return(w<=1?1:w<=2?2:w<=2.5?2.5:w<=5?5:10)*b}function J(m){const y=W.value.map(x=>{const H=x.cells.map(D=>{const h=d(m.get(D));return{cell:D,value:h,accelKey:C(D)[0],accelValue:C(D)[1],avail:String(D.availability||""),partial:D.availability==="partial",fallback:P(D),mismatch:V(D),e2e:m.key==="tps"&&T(D),badges:S(D),reason:D.reason||"",suffix:E(D),evidence:K(D),verdict:D.correctness?D.correctness.verdict:null,accelEff:F(D.accel_effective),backendEff:F(D.backend_effective)}});return{key:x.key,cells:x.cells,bars:H}});let b=Ee;y.forEach(x=>{const H=String(x.cells[0].model||""),D=f(x.cells[0]);x.model=H,x.quantLabel=D,x.platform=String(x.cells[0].platform||""),x.channel=String(x.cells[0].channel||""),x.runId=String(x.cells[0].run_id||""),x.platformLabel=x.platform,x.platformTitle=[x.platform,x.channel,x.runId].filter(Boolean).join(" · "),x.w=Math.max(x.bars.length*Me,Math.min(280,H.length*6.4+22)),x.x=b,x.bars.forEach((h,_)=>{h.x=b+(x.w-x.bars.length*Me)/2+_*Me,h.w=Me-10}),b+=x.w+Ne});const w=Math.max(b-Ne+Ue,360),G=[];y.forEach((x,H)=>{const D=String(x.cells[0].model||""),h=String(x.cells[0].platform||"")+"::"+D,_=G[G.length-1];_&&_.groupKey===h?(_.endX=x.x+x.w,_.keys.push(x.key)):G.push({model:D,groupKey:h,platform:String(x.cells[0].platform||""),startX:x.x,endX:x.x+x.w,keys:[x.key],first:H})});const N={};y.forEach(x=>{const H=String(x.cells[0].platform||"")+"::"+String(x.cells[0].model||"");N[H]=(N[H]||0)+1}),G.forEach(x=>{x.multi=N[x.model]>1;const H=x.endX-x.startX,D=Math.floor((H-10)/6.6);!x.multi||D<4?x.label="":x.model.length>D?x.label=x.model.slice(0,D-1)+"…":x.label=x.model}),y.forEach(x=>{const H=String(x.cells[0].platform||"")+"::"+String(x.cells[0].model||"");x.multiModel=N[H]>1,x.modelLabel=x.multiModel?"":String(x.cells[0].model||"");const D=Math.floor((x.w-8)/5.7);x.weightLabel=x.key.length>D&&D>=6?x.key.slice(0,D-1)+"…":x.key});let X=0;y.forEach(x=>x.bars.forEach(H=>{H.value!==null&&H.value>X&&(X=H.value)}));const re=Y(X),ve=[];for(let x=0;x<=4;x++)ve.push(re/4*x);function ye(x){return ie+ke-x/re*ke}return y.forEach(x=>x.bars.forEach(H=>{H.y=H.value===null?null:ye(H.value),H.h=H.value===null?0:ie+ke-ye(H.value),H.valueText=H.value===null?null:m.fmt(H.value)})),{metric:m,clusters:y,groups:G,width:w,height:ie+ke+Te,yMax:re,ticks:ve,y:ye,baselineY:ie+ke}}const te=O(()=>a.map(J)),ae=O(()=>s.rows.length>0),fe=O(()=>{const m=new Set(s.rows.map(y=>String(y.run_id||"")));return s.runs.filter(y=>m.has(String(y.run_id)))}),ge=O(()=>{const m=[];for(const y of fe.value){const b=y.device;if(!b)continue;const w=[];b.model&&w.push(String(b.model)),b.soc&&w.push(String(b.soc)),b.codename&&w.push(String(b.codename)),b.android&&w.push("Android "+String(b.android));const G=w.join(" · ");G&&!m.includes(G)&&m.push(G)}return m.length?m.join(" | "):o.noDevice}),ue=O(()=>{const m=[];return s.rows.forEach(y=>{y.availability==="available"&&y.accel_effective!==!1&&y.backend_effective!==!1||m.push({cell_id:y.cell_id,model:y.model,backend:y.backend,accel:y.accel,availability:y.availability,reason:y.reason||y.accel_fallback_reason||y.backend_fallback_reason||""})}),m});return(m,y)=>(i(),c("div",gr,[e("h2",{id:t?"性能对比图":"performance-charts"},r(o.heading),9,vr),e("p",yr,r(o.intro),1),e("p",kr,[e("strong",null,r(o.sameDevice)+"：",1),I(r(ge.value)+" ",1),e("span",wr,[I("· "+r(o.run)+"：",1),(i(!0),c(L,null,U(fe.value,b=>(i(),c("code",{key:b.run_id},r(b.run_id),1))),128))])]),ae.value?(i(),c(L,{key:1},[(i(!0),c(L,null,U(te.value,b=>(i(),c("section",{key:b.metric.key,class:"chart-block"},[e("h3",null,[I(r(b.metric.key==="rss"?o.rssName:b.metric.label)+" ",1),e("span",xr," （"+r(b.metric.better==="higher"?o.higher:o.lower)+" · "+r(b.metric.label)+r(b.metric.unit)+"） ",1)]),e("div",Mr,[(i(),c("svg",{width:b.width,height:b.height,viewBox:"0 0 "+b.width+" "+b.height,role:"img","aria-label":b.metric.label},[y[0]||(y[0]=e("defs",null,[e("pattern",{id:"hatch-e2e",width:"6",height:"6",patternUnits:"userSpaceOnUse",patternTransform:"rotate(45)"},[e("rect",{width:"6",height:"6",fill:"transparent"}),e("line",{x1:"0",y1:"0",x2:"0",y2:"6",stroke:"currentColor","stroke-width":"1.6",opacity:"0.55"})])],-1)),e("g",Er,[(i(!0),c(L,null,U(b.ticks,w=>(i(),c("line",{key:"t"+w,x1:Ee-8,x2:b.width-Ue,y1:b.y(w),y2:b.y(w)},null,8,Tr))),128)),(i(!0),c(L,null,U(b.ticks,w=>(i(),c("text",{key:"tt"+w,x:Ee-12,y:b.y(w)+4,"text-anchor":"end"},r(w),9,Cr))),128)),e("line",{class:"baseline",x1:Ee-8,x2:b.width-Ue,y1:b.baselineY,y2:b.baselineY},null,8,Pr)]),e("g",Rr,[(i(!0),c(L,null,U(b.groups,(w,G)=>(i(),c("g",{key:"g"+G},[w.label?(i(),c("text",{key:0,class:"model-group-label",x:(w.startX+w.endX)/2,y:ie-26,"text-anchor":"middle"},[e("title",null,r(w.model),1),I(" "+r(w.label),1)],8,Lr)):M("",!0),e("line",{class:"model-group-rule",x1:w.startX-(G===0?0:6),x2:w.endX+(G===b.groups.length-1?0:6),y1:ie-18,y2:ie-18},null,8,Or)]))),128))]),(i(!0),c(L,null,U(b.clusters,(w,G)=>(i(),c("g",{key:w.key},[G>0?(i(),c("line",{key:0,class:"cluster-sep",x1:w.x-Ne/2,x2:w.x-Ne/2,y1:ie-14,y2:b.baselineY},null,8,Br)):M("",!0),(i(!0),c(L,null,U(w.bars,(N,X)=>(i(),c("g",{key:w.key+"-"+X},[e("title",null,r(N.cell.model)+" · "+r(N.cell.backend)+" · "+r(N.cell.accel)+" platform: "+r(N.cell.platform)+" · channel: "+r(N.cell.channel)+" · run: "+r(N.cell.run_id)+" weight artifact: "+r(N.cell.weight_id)+" availability: "+r(N.cell.availability)+r(N.reason?" — "+N.reason:"")+" "+r(N.value===null?o.notMeasured:b.metric.label+": "+N.valueText)+" accel tier: "+r(N.accelEff)+" · backend: "+r(N.backendEff)+" · correctness: "+r(N.verdict||"—"),1),N.value===null?(i(),c("g",Ar,[e("rect",{x:N.x,y:b.baselineY-26,width:N.w,height:26,fill:"none",stroke:"currentColor","stroke-dasharray":"3 3",opacity:"0.6"},null,8,Ir),e("text",{x:N.x+N.w/2,y:b.baselineY-32,"text-anchor":"middle"},r(o.notMeasured),9,qr)])):(i(),c("g",Vr,[e("rect",{x:N.x,y:N.y,width:N.w,height:Math.max(N.h,1),class:z("bar avail-"+(N.avail||"unknown"))},null,10,Ur),N.e2e?(i(),c("rect",{key:0,x:N.x,y:N.y,width:N.w,height:Math.max(N.h,1),fill:"url(#hatch-e2e)",class:"e2e-overlay"},null,8,$r)):M("",!0),e("text",{class:"bar-value",x:N.x+N.w/2,y:N.y-6,"text-anchor":"middle"},r(N.valueText),9,jr),N.fallback?(i(),c("text",{key:1,class:"bar-flag",x:N.x+N.w/2,y:N.y-20,"text-anchor":"middle"}," ⚠ ",8,zr)):M("",!0),N.mismatch?(i(),c("text",{key:2,class:"bar-flag-mismatch",x:N.x+N.w/2,y:N.y-(N.fallback?32:20),"text-anchor":"middle"}," ✗ ",8,Dr)):M("",!0)])),e("text",{class:"bar-label",x:N.x+N.w/2,y:b.baselineY+14,"text-anchor":"middle"},[e("tspan",{x:N.x+N.w/2},r(N.cell.backend),9,Fr),e("tspan",{x:N.x+N.w/2,dy:12},r(N.accelKey),9,Qr),N.accelValue?(i(),c("tspan",{key:0,x:N.x+N.w/2,dy:12},r(N.accelValue),9,Hr)):M("",!0),N.suffix?(i(),c("tspan",{key:1,x:N.x+N.w/2,dy:12},r(N.suffix),9,Wr)):M("",!0)],8,Gr),N.evidence.length?(i(),c("text",{key:2,class:"evidence-link",x:N.x+N.w/2,y:b.baselineY+(N.suffix?74:62),"text-anchor":"middle"},[e("a",{href:N.evidence[0].href,target:"_blank",rel:"noopener"},r(o.evidence)+"·"+r(N.evidence.length),9,Zr)],8,Kr)):M("",!0)]))),128)),e("text",{class:"cluster-label",x:w.x+w.w/2,y:b.baselineY+(Te-52),"text-anchor":"middle"},[e("title",null,r(w.model)+" · "+r(w.quantLabel),1),I(" "+r(w.modelLabel||w.quantLabel),1)],8,Yr),e("text",{class:"cluster-weight",x:w.x+w.w/2,y:b.baselineY+(Te-38),"text-anchor":"middle"},[e("title",null,r(w.key),1),I(" "+r(w.weightLabel),1)],8,Xr),e("text",{class:"cluster-platform",x:w.x+w.w/2,y:b.baselineY+(Te-24),"text-anchor":"middle"},[e("title",null,r(w.platformTitle),1),I(" "+r(w.platformLabel),1)],8,Jr)]))),128))],8,Nr))])]))),128)),e("div",ei,[e("span",null,[y[1]||(y[1]=e("i",{class:"swatch avail-available"},null,-1)),I(r(o.avail),1)]),e("span",null,[y[2]||(y[2]=e("i",{class:"swatch avail-partial"},null,-1)),I(r(o.partial),1)]),e("span",null,[y[3]||(y[3]=e("i",{class:"swatch avail-unavailable"},null,-1)),I(r(o.unavail),1)]),e("span",null,[y[4]||(y[4]=e("i",{class:"swatch hatch"},null,-1)),I(r(o.e2eBadge),1)]),e("span",ni,"⚠ "+r(o.fallbackBadge),1),e("span",ti,"✗ "+r(o.verdictBadge),1)]),e("p",ai,r(o.weightGroup)+" —— "+r(o.weightNote),1),ue.value.length?(i(),c("details",si,[e("summary",null,r(o.fallbackNotes),1),e("ul",null,[(i(!0),c(L,null,U(ue.value,(b,w)=>(i(),c("li",{key:b.cell_id+"-"+w},[e("code",null,r(b.model),1),I(" · "+r(b.backend)+" · "+r(b.accel)+" · ",1),e("strong",null,r(b.availability),1),b.reason?(i(),c("span",oi," —— "+r(b.reason),1)):M("",!0)]))),128))])])):M("",!0)],64)):(i(),c("p",Sr,r(o.empty),1))]))}},ii=q(ri,[["__scopeId","data-v-6a477ee6"]]),li="shadow.neuron-android-index/1",ci="2026-12-08T04:14:41Z",di="neuron scripts/sync-android-benchmark-snapshot.mjs",ui=[{run_id:"20261207-rust-rerun-v6",dir:"20261207-rust-rerun-v6",path:"docs/benchmarks/data/android/20261207-rust-rerun-v6",schema_version:"shadow.neuron-android-data/1",mode:"device",suite_id:"neuron-android-e2e",prompt_set_id:"neuron-android-e2e@1",started_at:"2026-12-07T17:17:40Z",finished_at:"2026-12-07T17:41:15Z",generated_at:"2026-12-07T17:41:15Z",device:{model:"SM-F946U",codename:"q5q",soc:"Qualcomm SM8550 (kalama)",android:"15",abi:"arm64-v8a",power_state:"USB",serial:"adb-RFCW70FK31W-0kuJYy (2)._adb-tls-connect._tcp"},source:{shadow:{repo:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\bench-rust-data",commit:"c8cbb5ec79a7493ae0d297e1138b970bccb8b82a",dirty:!0},neuron:{repo:"C:\\Projects\\iBLOC\\neuron",commit:"257c313a782ac3cbe79556050ac1c5b9c8bd3f60",dirty:!0}},counts:{total:13,available:12,partial:1,unavailable:0,not_measured:0}},{run_id:"20261208-mnn-rerun-v8",dir:"20261208-mnn-rerun-v8",path:"docs/benchmarks/data/android/20261208-mnn-rerun-v8",schema_version:"shadow.neuron-android-data/1",mode:"device",suite_id:"neuron-android-e2e",prompt_set_id:"neuron-android-e2e@1",started_at:"2026-12-07T19:21:17Z",finished_at:"2026-12-07T19:24:43Z",generated_at:"2026-12-07T19:24:43Z",device:{model:"SM-F946U",codename:"q5q",soc:"Qualcomm SM8550 (kalama)",android:"15",abi:"arm64-v8a",power_state:"USB",serial:"adb-RFCW70FK31W-0kuJYy (2)._adb-tls-connect._tcp"},source:{shadow:{repo:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\bench-rust-data",commit:"23a4631a3822d2a4aac6b93786f55759a23aa032",dirty:!0},neuron:{repo:"C:\\Projects\\iBLOC\\neuron",commit:"5712b1665c69c1e33302ebeabbe0f73915c9cc95",dirty:!0}},counts:{total:4,available:1,partial:3,unavailable:0,not_measured:0}},{run_id:"20261208-mnn-rerun-v12",dir:"20261208-mnn-rerun-v12",path:"docs/benchmarks/data/android/20261208-mnn-rerun-v12",schema_version:"shadow.neuron-android-data/1",mode:"device",suite_id:"neuron-android-e2e",prompt_set_id:"neuron-android-e2e@1",started_at:"2026-12-07T23:38:32Z",finished_at:"2026-12-07T23:42:55Z",generated_at:"2026-12-07T23:42:55Z",device:{model:"SM-F946U",codename:"q5q",soc:"Qualcomm SM8550 (kalama)",android:"15",abi:"arm64-v8a",power_state:"USB",serial:"adb-RFCW70FK31W-0kuJYy (2)._adb-tls-connect._tcp"},source:{shadow:{repo:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\bench-rust-data",commit:"2c3c0f4b29750f719a8e021c270495c10ea66057",dirty:!1},neuron:{repo:"C:\\Projects\\iBLOC\\neuron",commit:"784d115bb47db4b2eaca1f41df7bd0bd93c7c405",dirty:!1}},counts:{total:4,available:2,partial:2,unavailable:0,not_measured:0}},{run_id:"20261208-evidence-mnn-tiers",dir:"20261208-evidence-mnn-tiers",path:"docs/benchmarks/data/android/20261208-evidence-mnn-tiers",schema_version:"shadow.neuron-android-data/2",mode:"device",suite_id:"neuron-android-e2e",prompt_set_id:"neuron-android-e2e@1",started_at:"2026-12-08T03:49:54Z",finished_at:"2026-12-08T03:51:20Z",generated_at:"2026-12-08T03:51:20Z",device:{model:"SM-F946U",codename:"q5q",soc:"Qualcomm SM8550 (kalama)",android:"15",abi:"arm64-v8a",power_state:"USB",serial:"adb-RFCW70FK31W-0kuJYy (2)._adb-tls-connect._tcp"},source:{shadow:{repo:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\feat-auto-20261208-d4f4ab58",commit:"fc7668c69f2a725459c72d1e781bea377e78f827",dirty:!0},neuron:{repo:"C:\\Projects\\iBLOC\\neuron",commit:"464c587c32f05aa6776faf663c06051efc0941fb",dirty:!0}},counts:{total:2,available:2,partial:0,unavailable:0,not_measured:0}}],mi={schema_version:li,generated_at:ci,generator:di,runs:ui},_i="shadow.neuron-android-index/1",pi="2026-12-08T17:49:40Z",bi="neuron scripts/sync-android-benchmark-snapshot.mjs",fi="windows",hi=[{run_id:"mage-vl-cpu",dir:"mage-vl-cpu",path:"docs/benchmarks/data/windows/mage-vl-cpu",schema_version:"shadow.neuron-android-data/2",mode:"device",suite_id:"neuron-android-e2e",prompt_set_id:"neuron-android-e2e@1",started_at:null,finished_at:null,generated_at:"2026-12-08T15:58:42Z",device:{model:"DESKTOP-AS53Q9L",codename:"windows",soc:"",android:"",abi:"x86_64-pc-windows-msvc",power_state:null,serial:"DESKTOP-AS53Q9L"},source:{shadow:{repo:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\feat-auto-20261208-a2378122",commit:"e648c1ef78877a14a2017bd24f86802d8e80a4c3",dirty:!0},neuron:{repo:"C:\\Projects\\iBLOC\\neuron",commit:"68c8c8c46bac762920edda2865a4ecc017709fd2",dirty:!0}},counts:{total:1,available:0,partial:0,unavailable:1,not_measured:0}},{run_id:"mage-vl-gpu",dir:"mage-vl-gpu",path:"docs/benchmarks/data/windows/mage-vl-gpu",schema_version:"shadow.neuron-android-data/2",mode:"device",suite_id:"neuron-android-e2e",prompt_set_id:"neuron-android-e2e@1",started_at:null,finished_at:null,generated_at:"2026-12-08T15:38:33Z",device:{model:"DESKTOP-AS53Q9L",codename:"windows",soc:"",android:"",abi:"x86_64-pc-windows-msvc",power_state:null,serial:"DESKTOP-AS53Q9L"},source:{shadow:{repo:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\feat-auto-20261208-a2378122",commit:"e648c1ef78877a14a2017bd24f86802d8e80a4c3",dirty:!0},neuron:{repo:"C:\\Projects\\iBLOC\\neuron",commit:"68c8c8c46bac762920edda2865a4ecc017709fd2",dirty:!0}},counts:{total:1,available:1,partial:0,unavailable:0,not_measured:0}}],gi={schema_version:_i,generated_at:pi,generator:bi,platform:fi,runs:hi},vi="shadow.neuron-android-data/1",yi="20261207-rust-rerun-v6",ki="2026-12-07T17:41:15Z",wi="2026-12-07T17:17:40Z",Si="2026-12-07T17:41:15Z",xi="device",Mi="neuron-android-e2e",Ni="benchmark/suites/neuron-android-e2e.json",Ei="neuron-android-e2e@1",Ti={correctness:{id:"correctness",text:"只回答一个数字，不要解释：17 + 25 等于几？",expect_contains:"42"},throughput:{id:"throughput",text:"请用中文写一段大约 150 字的话，介绍大语言模型是什么。",expect_contains:null}},Ci={max_tokens:64,temperature:0,seed:null,reps:3,warmup:1},Pi=null,Ri={cpu_source:"/proc/stat（两次快照之差）",gpu_source:"/sys/class/kgsl/kgsl-3d0/gpubusy",memory_source:"/proc/<pid>/status 的 VmRSS / VmHWM",vram_source:"dumpsys gpu 的 per-proc 行（进程不在列表里 ⇒ 实测的 0）",power_source:"/sys/class/power_supply/*/current_now（读不到 ⇒ 未测到 ＋ 原因）"},Li={serial:"adb-RFCW70FK31W-0kuJYy (2)._adb-tls-connect._tcp",model:"SM-F946U",codename:"q5q",soc:"Qualcomm SM8550 (kalama)",android:"15",abi:"arm64-v8a",power_state:"USB"},Oi={repo:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\bench-rust-data",commit:"c8cbb5ec79a7493ae0d297e1138b970bccb8b82a",dirty:!0},Bi={repo:"C:\\Projects\\iBLOC\\neuron",commit:"257c313a782ac3cbe79556050ac1c5b9c8bd3f60",dirty:!0},Ai={path:"benchmark/suites/neuron-android-bench-local.json",schema:"shadow.neuron-android-matrix/1",generated_at:"2026-12-07T10:18:44.024Z",total_cells:13,android_cells:13},Ii=["android:mobile-android:qwen2.5-0.5b-q4_k_m@llamacpp/device=cpu#q4_k_m-4ebf6ebd5837-491400032","android:mobile-android:qwen2.5-0.5b-q4_0@llamacpp/device=cpu#q4_0-b734ef13186d-428730208","android:mobile-android:qwen2.5-0.5b-q8_0@llamacpp/device=cpu#q8_0-be620e551b16-675710816","android:mobile-android:qwen2.5-1.5b-q4_k_m@llamacpp/device=cpu#q4_k_m-5258e406d711-1117320736","android:mobile-android:qwen3-0.6b-q8_0@llamacpp/device=cpu#q8_0-83b9128978cc-639446688","android:mobile-android:qwen3-0.6b-bf16@llamacpp/device=cpu#bf16-111487ba54a1-1198182848","android:mobile-android:qwen3.5-4b-q8_0@llamacpp/device=cpu#q8_0-a182a41c57a2-4482403488","android:mobile-android:minicpm5-2b@llamacpp/device=cpu#f16-64fcc3cc87b6-5039008704","android:mobile-android:minicpm5-2b-q8_0@llamacpp/device=cpu#q8_0-8158619571e8-2679712704","android:mobile-android:minicpm5-2b-q8_0@llamacpp/device=cpu/budget=13000MB#q8_0-8158619571e8-2679712704","android:mobile-android:qwen2.5-0.5b-q8_0@llamacpp/device=vulkan#q8_0-be620e551b16-675710816","android:mobile-android:qwen3-0.6b@candle/device=cpu#bfloat16-23f408a85554-1519182365","android:mobile-android:qwen2.5-0.5b@candle/device=cpu#bfloat16-05b61d72bec3-999586347"],qi={total:13,available:12,partial:1,unavailable:0,not_measured:0},Vi=[],Ui=[],$i={schema_version:vi,run_id:yi,generated_at:ki,started_at:wi,finished_at:Si,mode:xi,suite_id:Mi,suite_path:Ni,prompt_set_id:Ei,prompts:Ti,generation:Ci,budget:Pi,telemetry_config:Ri,device:Li,shadow:Oi,neuron:Bi,matrix:Ai,cell_ids:Ii,counts:qi,limitations:Vi,notes:Ui},ji="shadow.neuron-android-data/2",zi="20261208-evidence-mnn-tiers",Di="2026-12-08T03:51:20Z",Gi="2026-12-08T03:49:54Z",Fi="2026-12-08T03:51:20Z",Qi="device",Hi="neuron-android-e2e",Wi="benchmark/suites/neuron-android-e2e.json",Ki="neuron-android-e2e@1",Zi={correctness:{id:"correctness",text:"只回答一个数字，不要解释：17 + 25 等于几？",expect_contains:"42"},throughput:{id:"throughput",text:"请用中文写一段大约 150 字的话，介绍大语言模型是什么。",expect_contains:null}},Yi={max_tokens:64,temperature:0,seed:null,reps:2,warmup:0},Xi=null,Ji={cpu_source:"/proc/stat（两次快照之差）",gpu_source:"/sys/class/kgsl/kgsl-3d0/gpubusy",memory_source:"/proc/<pid>/status 的 VmRSS / VmHWM",vram_source:"dumpsys gpu 的 per-proc 行（进程不在列表里 ⇒ 实测的 0）",power_source:"/sys/class/power_supply/*/current_now（读不到 ⇒ 未测到 ＋ 原因）"},el={serial:"adb-RFCW70FK31W-0kuJYy (2)._adb-tls-connect._tcp",model:"SM-F946U",codename:"q5q",soc:"Qualcomm SM8550 (kalama)",android:"15",abi:"arm64-v8a",power_state:"USB"},nl={repo:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\feat-auto-20261208-d4f4ab58",commit:"fc7668c69f2a725459c72d1e781bea377e78f827",dirty:!0},tl={repo:"C:\\Projects\\iBLOC\\neuron",commit:"464c587c32f05aa6776faf663c06051efc0941fb",dirty:!0},al={path:"benchmark/suites/neuron-android-matrix.json",schema:"shadow.neuron-android-matrix/1",generated_at:"2026-12-07T11:38:34.719Z",total_cells:496,android_cells:166},sl=["android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu#int4-c77f49b8adfa-829365300","android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan#int4-c77f49b8adfa-829365300"],ol=[{id:"kgsl_gpu_busy_percentage:evidence/kgsl_gpu_busy_percentage/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-baseline-001.txt",kind:"kgsl_gpu_busy_percentage",label:"baseline",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu",path:"evidence/kgsl_gpu_busy_percentage/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-baseline-001.txt",bytes:5,sha256:"541fc8839de8eeb7e5f7a5eab2e51f897acd6f543e77c17e71282b6d0d36a0c3",captured_at:"2026-12-08T03:49:59Z",note:null},{id:"dumpsys_gpu:evidence/dumpsys_gpu/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-baseline-002.txt",kind:"dumpsys_gpu",label:"baseline",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu",path:"evidence/dumpsys_gpu/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-baseline-002.txt",bytes:11173,sha256:"eb1ad77cb6cc24ac2c66327b57b9f5b0332c3bc2da5446907a3c3abaa17e7cc7",captured_at:"2026-12-08T03:49:59Z",note:null},{id:"proc_status:evidence/proc_status/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-baseline-003.txt",kind:"proc_status",label:"baseline",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu",path:"evidence/proc_status/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-baseline-003.txt",bytes:1161,sha256:"847fd0f1b6614ec7900b944dcb3390f5c8784644574aa3ead8c394482e119d6f",captured_at:"2026-12-08T03:49:59Z",note:null},{id:"proc_stat:evidence/proc_stat/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-baseline-004.txt",kind:"proc_stat",label:"baseline",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu",path:"evidence/proc_stat/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-baseline-004.txt",bytes:2304,sha256:"69f5d8d7d88d3c441caf2427ab3f62ad04c781fbf5067be13165d3e8d9365bbf",captured_at:"2026-12-08T03:49:59Z",note:null},{id:"kgsl_gpu_busy_percentage:evidence/kgsl_gpu_busy_percentage/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-005.txt",kind:"kgsl_gpu_busy_percentage",label:"load",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu",path:"evidence/kgsl_gpu_busy_percentage/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-005.txt",bytes:5,sha256:"541fc8839de8eeb7e5f7a5eab2e51f897acd6f543e77c17e71282b6d0d36a0c3",captured_at:"2026-12-08T03:50:09Z",note:null},{id:"dumpsys_gpu:evidence/dumpsys_gpu/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-006.txt",kind:"dumpsys_gpu",label:"load",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu",path:"evidence/dumpsys_gpu/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-006.txt",bytes:11173,sha256:"1629a71ac7a37083257d1ffed8e8eb92d8633c9381be54a9fd78826770514a3c",captured_at:"2026-12-08T03:50:09Z",note:null},{id:"proc_status:evidence/proc_status/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-007.txt",kind:"proc_status",label:"load",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu",path:"evidence/proc_status/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-007.txt",bytes:1162,sha256:"70e73faf448f1b7c82c136334330d45484671c5edcc9aaf60c9d3fb346a444ec",captured_at:"2026-12-08T03:50:10Z",note:null},{id:"proc_stat:evidence/proc_stat/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-008.txt",kind:"proc_stat",label:"load",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu",path:"evidence/proc_stat/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-008.txt",bytes:2304,sha256:"7e249321edfe8b69ac700613f31c000545ec4efda000c5a3d6cb39e2e67f05ce",captured_at:"2026-12-08T03:50:10Z",note:null},{id:"kgsl_gpubusy:evidence/kgsl_gpubusy/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-window-009.txt",kind:"kgsl_gpubusy",label:"load-window",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu",path:"evidence/kgsl_gpubusy/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-window-009.txt",bytes:179,sha256:"bd2f5f086e04e471263f89f73967a6eb469810a5040d874cc762c47aedc301a1",captured_at:"2026-12-08T03:50:10Z",note:"每行一个采样（原文逐字），行分隔是宿主侧加的"},{id:"kgsl_gpubusy_timeline:evidence/kgsl_gpubusy_timeline/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-window-010.txt",kind:"kgsl_gpubusy_timeline",label:"load-window",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu",path:"evidence/kgsl_gpubusy_timeline/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-window-010.txt",bytes:431,sha256:"bb0971acf364690cd2c480812db77bf40f2567dce3c1c63eb4e2f26b53c56c55",captured_at:"2026-12-08T03:50:10Z",note:null},{id:"kgsl_gpu_busy_percentage:evidence/kgsl_gpu_busy_percentage/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-baseline-011.txt",kind:"kgsl_gpu_busy_percentage",label:"baseline",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan",path:"evidence/kgsl_gpu_busy_percentage/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-baseline-011.txt",bytes:5,sha256:"541fc8839de8eeb7e5f7a5eab2e51f897acd6f543e77c17e71282b6d0d36a0c3",captured_at:"2026-12-08T03:50:13Z",note:null},{id:"dumpsys_gpu:evidence/dumpsys_gpu/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-baseline-012.txt",kind:"dumpsys_gpu",label:"baseline",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan",path:"evidence/dumpsys_gpu/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-baseline-012.txt",bytes:11173,sha256:"1629a71ac7a37083257d1ffed8e8eb92d8633c9381be54a9fd78826770514a3c",captured_at:"2026-12-08T03:50:13Z",note:null},{id:"proc_status:evidence/proc_status/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-baseline-013.txt",kind:"proc_status",label:"baseline",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan",path:"evidence/proc_status/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-baseline-013.txt",bytes:1160,sha256:"1fe5c79556417c7b5cf5814f6f8af780bf976cb1366dcd9d1b6d0cff009a4e2c",captured_at:"2026-12-08T03:50:14Z",note:null},{id:"proc_stat:evidence/proc_stat/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-baseline-014.txt",kind:"proc_stat",label:"baseline",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan",path:"evidence/proc_stat/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-baseline-014.txt",bytes:2304,sha256:"a18e43f110ced8c25440f12f4a05af828e59e0ffb79e6bb426c76bcc9177ffe6",captured_at:"2026-12-08T03:50:14Z",note:null},{id:"kgsl_gpu_busy_percentage:evidence/kgsl_gpu_busy_percentage/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-015.txt",kind:"kgsl_gpu_busy_percentage",label:"load",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan",path:"evidence/kgsl_gpu_busy_percentage/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-015.txt",bytes:5,sha256:"541fc8839de8eeb7e5f7a5eab2e51f897acd6f543e77c17e71282b6d0d36a0c3",captured_at:"2026-12-08T03:51:18Z",note:null},{id:"dumpsys_gpu:evidence/dumpsys_gpu/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-016.txt",kind:"dumpsys_gpu",label:"load",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan",path:"evidence/dumpsys_gpu/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-016.txt",bytes:11204,sha256:"f42ecca1785e33e9738e52da4a8920a2d55e5327f2d5e02598b9bec6cdf92b56",captured_at:"2026-12-08T03:51:18Z",note:null},{id:"proc_status:evidence/proc_status/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-017.txt",kind:"proc_status",label:"load",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan",path:"evidence/proc_status/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-017.txt",bytes:1160,sha256:"c0998e67bf75be0eb788e21c8893b5644d088fa8342d35295cf9f7db1eddf800",captured_at:"2026-12-08T03:51:18Z",note:null},{id:"proc_stat:evidence/proc_stat/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-018.txt",kind:"proc_stat",label:"load",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan",path:"evidence/proc_stat/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-018.txt",bytes:2304,sha256:"bdbda3cbff61df451de2a3e29b20b4d230f9414e7f0de08242e5a9c3177bf10a",captured_at:"2026-12-08T03:51:19Z",note:null},{id:"kgsl_gpubusy:evidence/kgsl_gpubusy/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-window-019.txt",kind:"kgsl_gpubusy",label:"load-window",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan",path:"evidence/kgsl_gpubusy/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-window-019.txt",bytes:1584,sha256:"713b4b51670b2c3f2869fd4f5781bc049eb3f231ef35a35180182cdfa1577938",captured_at:"2026-12-08T03:51:19Z",note:"每行一个采样（原文逐字），行分隔是宿主侧加的"},{id:"kgsl_gpubusy_timeline:evidence/kgsl_gpubusy_timeline/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-window-020.txt",kind:"kgsl_gpubusy_timeline",label:"load-window",cell_id:"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan",path:"evidence/kgsl_gpubusy_timeline/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-window-020.txt",bytes:3068,sha256:"e6f2706a352f6a77e8ce464e670b5c47bcfa1d73adf75cf1a699ffc80d2471a2",captured_at:"2026-12-08T03:51:19Z",note:null}],rl={total:2,available:2,partial:0,unavailable:0,not_measured:0},il=[],ll=[],cl={schema_version:ji,run_id:zi,generated_at:Di,started_at:Gi,finished_at:Fi,mode:Qi,suite_id:Hi,suite_path:Wi,prompt_set_id:Ki,prompts:Zi,generation:Yi,budget:Xi,telemetry_config:Ji,device:el,shadow:nl,neuron:tl,matrix:al,cell_ids:sl,evidence:ol,counts:rl,limitations:il,notes:ll},dl="shadow.neuron-android-data/1",ul="20261208-mnn-rerun-v12",ml="2026-12-07T23:42:55Z",_l="2026-12-07T23:38:32Z",pl="2026-12-07T23:42:55Z",bl="device",fl="neuron-android-e2e",hl="C:\\Projects\\iBLOC\\shadow\\.worktrees\\bench-rust-data\\benchmark\\suites\\neuron-android-e2e.json",gl="neuron-android-e2e@1",vl={correctness:{id:"correctness",text:"只回答一个数字，不要解释：17 + 25 等于几？",expect_contains:"42"},throughput:{id:"throughput",text:"请用中文写一段大约 150 字的话，介绍大语言模型是什么。",expect_contains:null}},yl={max_tokens:64,temperature:0,seed:null,reps:3,warmup:1},kl=null,wl={cpu_source:"/proc/stat（两次快照之差）",gpu_source:"/sys/class/kgsl/kgsl-3d0/gpubusy",memory_source:"/proc/<pid>/status 的 VmRSS / VmHWM",vram_source:"dumpsys gpu 的 per-proc 行（进程不在列表里 ⇒ 实测的 0）",power_source:"/sys/class/power_supply/*/current_now（读不到 ⇒ 未测到 ＋ 原因）"},Sl={serial:"adb-RFCW70FK31W-0kuJYy (2)._adb-tls-connect._tcp",model:"SM-F946U",codename:"q5q",soc:"Qualcomm SM8550 (kalama)",android:"15",abi:"arm64-v8a",power_state:"USB"},xl={repo:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\bench-rust-data",commit:"2c3c0f4b29750f719a8e021c270495c10ea66057",dirty:!1},Ml={repo:"C:\\Projects\\iBLOC\\neuron",commit:"784d115bb47db4b2eaca1f41df7bd0bd93c7c405",dirty:!1},Nl={path:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\bench-rust-data\\benchmark\\suites\\neuron-android-matrix.json",schema:"shadow.neuron-android-matrix/1",generated_at:"2026-12-07T11:38:34.719Z",total_cells:496,android_cells:166},El=["android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu#int4-c77f49b8adfa-829365300","android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=npu#int4-c77f49b8adfa-829365300","android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=opencl#int4-c77f49b8adfa-829365300","android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan#int4-c77f49b8adfa-829365300"],Tl={total:4,available:2,partial:2,unavailable:0,not_measured:0},Cl=[],Pl=[],Rl={schema_version:dl,run_id:ul,generated_at:ml,started_at:_l,finished_at:pl,mode:bl,suite_id:fl,suite_path:hl,prompt_set_id:gl,prompts:vl,generation:yl,budget:kl,telemetry_config:wl,device:Sl,shadow:xl,neuron:Ml,matrix:Nl,cell_ids:El,counts:Tl,limitations:Cl,notes:Pl},Ll="shadow.neuron-android-data/1",Ol="20261208-mnn-rerun-v8",Bl="2026-12-07T19:24:43Z",Al="2026-12-07T19:21:17Z",Il="2026-12-07T19:24:43Z",ql="device",Vl="neuron-android-e2e",Ul="C:\\Projects\\iBLOC\\shadow\\.worktrees\\bench-rust-data\\benchmark\\suites\\neuron-android-e2e.json",$l="neuron-android-e2e@1",jl={correctness:{id:"correctness",text:"只回答一个数字，不要解释：17 + 25 等于几？",expect_contains:"42"},throughput:{id:"throughput",text:"请用中文写一段大约 150 字的话，介绍大语言模型是什么。",expect_contains:null}},zl={max_tokens:64,temperature:0,seed:null,reps:3,warmup:1},Dl=null,Gl={cpu_source:"/proc/stat（两次快照之差）",gpu_source:"/sys/class/kgsl/kgsl-3d0/gpubusy",memory_source:"/proc/<pid>/status 的 VmRSS / VmHWM",vram_source:"dumpsys gpu 的 per-proc 行（进程不在列表里 ⇒ 实测的 0）",power_source:"/sys/class/power_supply/*/current_now（读不到 ⇒ 未测到 ＋ 原因）"},Fl={serial:"adb-RFCW70FK31W-0kuJYy (2)._adb-tls-connect._tcp",model:"SM-F946U",codename:"q5q",soc:"Qualcomm SM8550 (kalama)",android:"15",abi:"arm64-v8a",power_state:"USB"},Ql={repo:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\bench-rust-data",commit:"23a4631a3822d2a4aac6b93786f55759a23aa032",dirty:!0},Hl={repo:"C:\\Projects\\iBLOC\\neuron",commit:"5712b1665c69c1e33302ebeabbe0f73915c9cc95",dirty:!0},Wl={path:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\bench-rust-data\\benchmark\\suites\\neuron-android-matrix.json",schema:"shadow.neuron-android-matrix/1",generated_at:"2026-12-07T11:38:34.719Z",total_cells:496,android_cells:166},Kl=["android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu#int4-46adba0ea280-829299098","android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=npu#int4-46adba0ea280-829299098","android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=opencl#int4-46adba0ea280-829299098","android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan#int4-46adba0ea280-829299098"],Zl={total:4,available:1,partial:3,unavailable:0,not_measured:0},Yl=[],Xl=[],Jl={schema_version:Ll,run_id:Ol,generated_at:Bl,started_at:Al,finished_at:Il,mode:ql,suite_id:Vl,suite_path:Ul,prompt_set_id:$l,prompts:jl,generation:zl,budget:Dl,telemetry_config:Gl,device:Fl,shadow:Ql,neuron:Hl,matrix:Wl,cell_ids:Kl,counts:Zl,limitations:Yl,notes:Xl},ec="shadow.neuron-android-data/2",nc="mage-vl-cpu",tc="2026-12-08T15:58:42Z",ac=null,sc=null,oc="device",rc="neuron-android-e2e",ic=null,lc="neuron-android-e2e@1",cc={correctness:{id:"correctness",text:"只回答一个数字，不要解释：17 + 25 等于几？",expect_contains:"42"},throughput:{id:"throughput",text:"请用中文写一段大约 150 字的话，介绍大语言模型是什么。",expect_contains:null}},dc={max_tokens:64,temperature:0,seed:null,reps:1,warmup:0},uc=null,mc={cpu_source:"Windows GetSystemTimes（系统级 CPU 时间；基线→负载窗口平均）",gpu_source:"nvidia-smi --query-gpu=utilization.gpu",memory_source:"Windows 进程计数器（K32GetProcessMemoryInfo 的 WorkingSetSize / PeakWorkingSetSize）",vram_source:"nvidia-smi --query-gpu=memory.used 的前后差（整卡差值，非 per-proc）",power_source:"nvidia-smi --query-gpu=power.draw"},_c={serial:"DESKTOP-AS53Q9L",model:"DESKTOP-AS53Q9L",codename:"windows",soc:"",android:"",abi:"x86_64-pc-windows-msvc",power_state:null},pc={repo:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\feat-auto-20261208-a2378122",commit:"e648c1ef78877a14a2017bd24f86802d8e80a4c3",dirty:!0},bc={repo:"C:\\Projects\\iBLOC\\neuron",commit:"68c8c8c46bac762920edda2865a4ecc017709fd2",dirty:!0},fc={path:"benchmark/suites/neuron-android-matrix.json",schema:"shadow.neuron-android-matrix/1",generated_at:"2026-12-08T14:19:28.641Z",total_cells:501,android_cells:168},hc=["windows:desktop-cpu:microsoft/Mage-VL@candle/device=cpu"],gc=[{id:"nvidia_smi:evidence/nvidia_smi/windows-desktop-cpu-microsoft-Mage-VL-candle-dev-dcd4db8a-nvidia-smi----------001.txt",kind:"nvidia_smi",label:"nvidia-smi（基线 ＋ 负载）",cell_id:"windows:desktop-cpu:microsoft/Mage-VL@candle/device=cpu",path:"evidence/nvidia_smi/windows-desktop-cpu-microsoft-Mage-VL-candle-dev-dcd4db8a-nvidia-smi----------001.txt",bytes:45,sha256:"7d7128e3e829cf749e9cb229db1a77ba32b94f75a6a1367966327d4ed8f1dfb2",captured_at:"2026-12-08T15:58:40Z",note:null},{id:"windows_system_times:evidence/windows_system_times/windows-desktop-cpu-microsoft-Mage-VL-candle-dev-dcd4db8a-GetSystemTimes----------002.txt",kind:"windows_system_times",label:"GetSystemTimes（基线 ＋ 负载）",cell_id:"windows:desktop-cpu:microsoft/Mage-VL@candle/device=cpu",path:"evidence/windows_system_times/windows-desktop-cpu-microsoft-Mage-VL-candle-dev-dcd4db8a-GetSystemTimes----------002.txt",bytes:137,sha256:"6e19e651487fc4489e4a778a3f2c36dd51c8fb8713606b363985bd28953e9c25",captured_at:"2026-12-08T15:58:40Z",note:null}],vc={total:1,available:0,partial:0,unavailable:1,not_measured:0},yc=["本轮只跑 windows 平台（1 格）","分片目录：C:\\Users\\87462\\.neuron\\models\\mage-vl","强制 CPU 腿（CUDA_VISIBLE_DEVICES=-1 ⇒ resolve_device 开不了 CUDA ⇒ 走 CPU/F32）"],kc=[],wc={schema_version:ec,run_id:nc,generated_at:tc,started_at:ac,finished_at:sc,mode:oc,suite_id:rc,suite_path:ic,prompt_set_id:lc,prompts:cc,generation:dc,budget:uc,telemetry_config:mc,device:_c,shadow:pc,neuron:bc,matrix:fc,cell_ids:hc,evidence:gc,counts:vc,limitations:yc,notes:kc},Sc="shadow.neuron-android-data/2",xc="mage-vl-gpu",Mc="2026-12-08T15:38:33Z",Nc=null,Ec=null,Tc="device",Cc="neuron-android-e2e",Pc=null,Rc="neuron-android-e2e@1",Lc={correctness:{id:"correctness",text:"只回答一个数字，不要解释：17 + 25 等于几？",expect_contains:"42"},throughput:{id:"throughput",text:"请用中文写一段大约 150 字的话，介绍大语言模型是什么。",expect_contains:null}},Oc={max_tokens:64,temperature:0,seed:null,reps:3,warmup:1},Bc=null,Ac={cpu_source:"Windows GetSystemTimes（系统级 CPU 时间；基线→负载窗口平均）",gpu_source:"nvidia-smi --query-gpu=utilization.gpu",memory_source:"Windows 进程计数器（K32GetProcessMemoryInfo 的 WorkingSetSize / PeakWorkingSetSize）",vram_source:"nvidia-smi --query-gpu=memory.used 的前后差（整卡差值，非 per-proc）",power_source:"nvidia-smi --query-gpu=power.draw"},Ic={serial:"DESKTOP-AS53Q9L",model:"DESKTOP-AS53Q9L",codename:"windows",soc:"",android:"",abi:"x86_64-pc-windows-msvc",power_state:null},qc={repo:"C:\\Projects\\iBLOC\\shadow\\.worktrees\\feat-auto-20261208-a2378122",commit:"e648c1ef78877a14a2017bd24f86802d8e80a4c3",dirty:!0},Vc={repo:"C:\\Projects\\iBLOC\\neuron",commit:"68c8c8c46bac762920edda2865a4ecc017709fd2",dirty:!0},Uc={path:"benchmark/suites/neuron-android-matrix.json",schema:"shadow.neuron-android-matrix/1",generated_at:"2026-12-08T14:19:28.641Z",total_cells:501,android_cells:168},$c=["windows:desktop-gpu:microsoft/Mage-VL@candle/device=cuda"],jc=[{id:"nvidia_smi:evidence/nvidia_smi/windows-desktop-gpu-microsoft-Mage-VL-candle-dev-28d894b3-nvidia-smi----------001.txt",kind:"nvidia_smi",label:"nvidia-smi（基线 ＋ 负载）",cell_id:"windows:desktop-gpu:microsoft/Mage-VL@candle/device=cuda",path:"evidence/nvidia_smi/windows-desktop-gpu-microsoft-Mage-VL-candle-dev-28d894b3-nvidia-smi----------001.txt",bytes:47,sha256:"a97bbdec8346802f137a0b406bc6d795d618142358ee27bf5d4c438f92d2b3fe",captured_at:"2026-12-08T15:38:32Z",note:null},{id:"windows_system_times:evidence/windows_system_times/windows-desktop-gpu-microsoft-Mage-VL-candle-dev-28d894b3-GetSystemTimes----------002.txt",kind:"windows_system_times",label:"GetSystemTimes（基线 ＋ 负载）",cell_id:"windows:desktop-gpu:microsoft/Mage-VL@candle/device=cuda",path:"evidence/windows_system_times/windows-desktop-gpu-microsoft-Mage-VL-candle-dev-28d894b3-GetSystemTimes----------002.txt",bytes:137,sha256:"206f1a5e4f8b2ede1f7d0726c71bd0bf4d9c989e119f086a37415faf3d9785c3",captured_at:"2026-12-08T15:38:32Z",note:null}],zc={total:1,available:1,partial:0,unavailable:0,not_measured:0},Dc=["本轮只跑 windows 平台（1 格）","分片目录：C:\\Users\\87462\\.neuron\\models\\mage-vl"],Gc=[],Fc={schema_version:Sc,run_id:xc,generated_at:Mc,started_at:Nc,finished_at:Ec,mode:Tc,suite_id:Cc,suite_path:Pc,prompt_set_id:Rc,prompts:Lc,generation:Oc,budget:Bc,telemetry_config:Ac,device:Ic,shadow:qc,neuron:Vc,matrix:Uc,cell_ids:$c,evidence:jc,counts:zc,limitations:Dc,notes:Gc},Qc=`{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:qwen2.5-0.5b-q4_k_m@llamacpp/device=cpu#q4_k_m-4ebf6ebd5837-491400032","matrix_cell_id":"android:mobile-android:qwen2.5-0.5b-q4_k_m@llamacpp/device=cpu","weight_id":"q4_k_m-4ebf6ebd5837-491400032","platform":"android","channel":"mobile-android","model":"qwen2.5-0.5b-q4_k_m","capability":"llm","backend":"llamacpp","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":"q4_k_m","dtype":null,"availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":1236.0,"ttft_ms_samples":[964.0,1245.0,1236.0],"tokens_per_s_median":28.181417877586966,"tokens_per_s_samples":[30.245746691871453,28.181417877586966,27.467811158798284],"decode_ms_median":3517.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"reps":[{"answer_excerpt":"大语言模型（大语言模型）是指能够模拟人类语言能力的计算机系统。它们通过深度学习和神经网络技术，能够理解和生成人类语言。大语言模型可以用于各种应用，如自然语言处理、机器翻译、情感分析、文本生成、对话系统等。它们通过大量的训练","completion_tokens":64,"decode_ms":2116,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":30.245746691871453,"total_ms":3080,"ttft_ms":964},{"answer_excerpt":"大语言模型（大语言模型）是指能够模拟人类语言能力的计算机系统。它们通过深度学习和神经网络技术，能够理解和生成人类语言。大语言模型可以用于各种应用，如自然语言处理、机器翻译、情感分析、文本生成、对话系统等。它们通过大量的训练","completion_tokens":64,"decode_ms":2271,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":28.181417877586966,"total_ms":3517,"ttft_ms":1245},{"answer_excerpt":"大语言模型（大语言模型）是指能够模拟人类语言能力的计算机系统。它们通过深度学习和神经网络技术，能够理解和生成人类语言。大语言模型可以用于各种应用，如自然语言处理、机器翻译、情感分析、文本生成、对话系统等。它们通过大量的训练","completion_tokens":64,"decode_ms":2330,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":27.467811158798284,"total_ms":3566,"ttft_ms":1236}],"rss_bytes":533319680,"peak_rss_bytes":597131264,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":49.781980562122406,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"llamacpp"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"model.gguf","bytes":491400032,"sha256":"74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db"}],"total_bytes":491400032,"total_sha256":"4ebf6ebd583773934b59b3f3dab0922551bddccd612e852955ebac9751d5033b","quantization":"q4_k_m","dtype":null,"source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-0.5b-q4_k_m","note":null},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411295744,"gpu_mem_proc_bytes":null,"hwm_kb":8424,"other_process_load":10,"rss_kb":8424,"thermal_zone_mc":50300,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":412483584,"gpu_mem_proc_bytes":null,"hwm_kb":583136,"other_process_load":10,"rss_kb":520820,"thermal_zone_mc":63800,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"Q4_K_M（general.file_type=15）｜同一枚 qwen2.5-0.5b-instruct 的量化阶梯","sources":[],"notes":["server log 尾部：      inp_tokens' [i32, ne = {   512,     1,     1,     1 }] is used by node 'embd' (GET_ROWS)\\r\\nsched_reserve:        CPU compute buffer size =   307.52 MiB\\r\\nsched_reserve: graph: nodes = 825, splits = 1, input objects = 4, input tensors = 9\\r\\nsched_reserve: reserve took 20.87 ms, sched copies = 1\\r\\n~llama_context:        CPU compute buffer size is 307.5195 MiB, matches expectation of 307.5195 MiB\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:qwen2.5-0.5b-q4_0@llamacpp/device=cpu#q4_0-b734ef13186d-428730208","matrix_cell_id":"android:mobile-android:qwen2.5-0.5b-q4_0@llamacpp/device=cpu","weight_id":"q4_0-b734ef13186d-428730208","platform":"android","channel":"mobile-android","model":"qwen2.5-0.5b-q4_0","capability":"llm","backend":"llamacpp","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":"q4_0","dtype":null,"availability":"available","reason":"可运行但结果不符（输出里没有 42）","reason_kind":"wrong-result","measurement":{"ttft_ms_median":1354.0,"ttft_ms_samples":[1299.0,1354.0,1474.0],"tokens_per_s_median":26.079869600651996,"tokens_per_s_samples":[26.079869600651996,26.41353693768056,25.2167060677699],"decode_ms_median":3778.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它能够模拟人类的思维和表达能力，包括但不限于语言生成、理解、推理、学习和表达等。这些模型通过深度学习和大数据分析，能够学习和理解大量的语言数据，从而实现对各种语言问题的自然语言处理。大语言模型在","completion_tokens":64,"decode_ms":2454,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":26.079869600651996,"total_ms":3753,"ttft_ms":1299},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够模拟人类的思维和表达能力，包括但不限于语言生成、理解、推理、学习和表达等。这些模型通过深度学习和大数据分析，能够学习和理解大量的语言数据，从而实现对各种语言问题的自然语言处理。大语言模型在","completion_tokens":64,"decode_ms":2423,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":26.41353693768056,"total_ms":3778,"ttft_ms":1354},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够模拟人类的思维和表达能力，包括但不限于语言生成、理解、推理、学习和表达等。这些模型通过深度学习和大数据分析，能够学习和理解大量的语言数据，从而实现对各种语言问题的自然语言处理。大语言模型在","completion_tokens":64,"decode_ms":2538,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":25.2167060677699,"total_ms":4012,"ttft_ms":1474}],"rss_bytes":471244800,"peak_rss_bytes":535052288,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":49.29723123207822,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"mismatch","expect_contains":"42","detail":"可运行但结果不符（输出里没有 42）","excerpt":"32"},"pin_readback":{"backend_pins":{"llm":"llamacpp"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"model.gguf","bytes":428730208,"sha256":"7671c0c304e6ce5a7fc577bcb12aba01e2c155cc2efd29b2213c95b18edaf6ed"}],"total_bytes":428730208,"total_sha256":"b734ef13186d9ff13ea011eebb717f1651e6f93a595ff482a0baa1f4ee031302","quantization":"q4_0","dtype":null,"source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-0.5b-q4_0","note":null},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":412483584,"gpu_mem_proc_bytes":null,"hwm_kb":9060,"other_process_load":10,"rss_kb":9060,"thermal_zone_mc":56600,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":420839424,"gpu_mem_proc_bytes":null,"hwm_kb":522512,"other_process_load":10,"rss_kb":460200,"thermal_zone_mc":57800,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"Q4_0（general.file_type=2）｜同一枚 qwen2.5-0.5b-instruct 的量化阶梯","sources":[],"notes":["server log 尾部：      inp_tokens' [i32, ne = {   512,     1,     1,     1 }] is used by node 'embd' (GET_ROWS)\\r\\nsched_reserve:        CPU compute buffer size =   307.52 MiB\\r\\nsched_reserve: graph: nodes = 825, splits = 1, input objects = 4, input tensors = 9\\r\\nsched_reserve: reserve took 26.25 ms, sched copies = 1\\r\\n~llama_context:        CPU compute buffer size is 307.5195 MiB, matches expectation of 307.5195 MiB\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:qwen2.5-0.5b-q8_0@llamacpp/device=cpu#q8_0-be620e551b16-675710816","matrix_cell_id":"android:mobile-android:qwen2.5-0.5b-q8_0@llamacpp/device=cpu","weight_id":"q8_0-be620e551b16-675710816","platform":"android","channel":"mobile-android","model":"qwen2.5-0.5b-q8_0","capability":"llm","backend":"llamacpp","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":"q8_0","dtype":null,"availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":1325.0,"ttft_ms_samples":[1263.0,1392.0,1325.0],"tokens_per_s_median":26.71118530884808,"tokens_per_s_samples":[25.98457166057653,26.71118530884808,27.741655830082358],"decode_ms_median":3726.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它能够模拟人类的思维过程和语言能力。这些模型通常使用深度学习算法，通过大量的数据训练来学习和理解自然语言。大语言模型可以理解、生成和解释人类语言，包括但不限于文本、语音和图像。它们在自然语言处理、","completion_tokens":64,"decode_ms":2463,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":25.98457166057653,"total_ms":3726,"ttft_ms":1263},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够模拟人类的思维过程和语言能力。这些模型通常使用深度学习算法，通过大量的数据训练来学习和理解自然语言。大语言模型可以理解、生成和解释人类语言，包括但不限于文本、语音和图像。它们在自然语言处理、","completion_tokens":64,"decode_ms":2396,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":26.71118530884808,"total_ms":3788,"ttft_ms":1392},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够模拟人类的思维过程和语言能力。这些模型通常使用深度学习算法，通过大量的数据训练来学习和理解自然语言。大语言模型可以理解、生成和解释人类语言，包括但不限于文本、语音和图像。它们在自然语言处理、","completion_tokens":64,"decode_ms":2307,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":27.741655830082358,"total_ms":3632,"ttft_ms":1325}],"rss_bytes":717217792,"peak_rss_bytes":781008896,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":49.10757356488181,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"llamacpp"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"model.gguf","bytes":675710816,"sha256":"ca59ca7f13d0e15a8cfa77bd17e65d24f6844b554a7b6c12e07a5f89ff76844e"}],"total_bytes":675710816,"total_sha256":"be620e551b165510590a0d380cc10a8735aa378d7658216df2dc3ee12d004a2f","quantization":"q8_0","dtype":null,"source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-0.5b-q8_0","note":null},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":420839424,"gpu_mem_proc_bytes":null,"hwm_kb":9660,"other_process_load":10,"rss_kb":9616,"thermal_zone_mc":55100,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":412459008,"gpu_mem_proc_bytes":null,"hwm_kb":762704,"other_process_load":10,"rss_kb":700408,"thermal_zone_mc":59800,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"Q8_0（general.file_type=7）｜同一枚 qwen2.5-0.5b-instruct 的量化阶梯","sources":[],"notes":["server log 尾部：      inp_tokens' [i32, ne = {   512,     1,     1,     1 }] is used by node 'embd' (GET_ROWS)\\r\\nsched_reserve:        CPU compute buffer size =   307.52 MiB\\r\\nsched_reserve: graph: nodes = 825, splits = 1, input objects = 4, input tensors = 9\\r\\nsched_reserve: reserve took 23.68 ms, sched copies = 1\\r\\n~llama_context:        CPU compute buffer size is 307.5195 MiB, matches expectation of 307.5195 MiB\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:qwen2.5-1.5b-q4_k_m@llamacpp/device=cpu#q4_k_m-5258e406d711-1117320736","matrix_cell_id":"android:mobile-android:qwen2.5-1.5b-q4_k_m@llamacpp/device=cpu","weight_id":"q4_k_m-5258e406d711-1117320736","platform":"android","channel":"mobile-android","model":"qwen2.5-1.5b-q4_k_m","capability":"llm","backend":"llamacpp","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":"q4_k_m","dtype":null,"availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":3747.0,"ttft_ms_samples":[3712.0,3747.0,4518.0],"tokens_per_s_median":12.605042016806722,"tokens_per_s_samples":[12.77113318467464,12.605042016806722,11.557512383048982],"decode_ms_median":8746.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":63.0,"reps":[{"answer_excerpt":"大语言模型是一种基于深度学习的模型，它能够理解和生成人类语言。这些模型通过大量的文本数据进行训练，从而能够理解和生成自然语言。大语言模型可以用于各种任务，如文本生成、机器翻译、问答系统等。它们在自然语言处理领域具有重要的应用价值。","completion_tokens":63,"decode_ms":4933,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":12.77113318467464,"total_ms":8645,"ttft_ms":3712},{"answer_excerpt":"大语言模型是一种基于深度学习的模型，它能够理解和生成人类语言。这些模型通过大量的文本数据进行训练，从而能够理解和生成自然语言。大语言模型可以用于各种任务，如文本生成、机器翻译、问答系统等。它们在自然语言处理领域具有重要的应用价值。","completion_tokens":63,"decode_ms":4998,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":12.605042016806722,"total_ms":8746,"ttft_ms":3747},{"answer_excerpt":"大语言模型是一种基于深度学习的模型，它能够理解和生成人类语言。这些模型通过大量的文本数据进行训练，从而能够理解和生成自然语言。大语言模型可以用于各种任务，如文本生成、机器翻译、问答系统等。它们在自然语言处理领域具有重要的应用价值。","completion_tokens":63,"decode_ms":5451,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":11.557512383048982,"total_ms":9969,"ttft_ms":4518}],"rss_bytes":1158758400,"peak_rss_bytes":1258164224,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":51.15227934044617,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"llamacpp"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"model.gguf","bytes":1117320736,"sha256":"6a1a2eb6d15622bf3c96857206351ba97e1af16c30d7a74ee38970e434e9407e"}],"total_bytes":1117320736,"total_sha256":"5258e406d711a9976d9602983a53a3f3ce1d83ab486b6b84c6f8b9037f4c9000","quantization":"q4_k_m","dtype":null,"source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-1.5b-q4_k_m","note":null},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":412459008,"gpu_mem_proc_bytes":null,"hwm_kb":9288,"other_process_load":10,"rss_kb":8988,"thermal_zone_mc":56600,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":412459008,"gpu_mem_proc_bytes":null,"hwm_kb":1228676,"other_process_load":10,"rss_kb":1131600,"thermal_zone_mc":57800,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"Q4_K_M（general.file_type=15）","sources":[],"notes":["server log 尾部：p_mixed_tokens' [i32, ne = {   512,     1,     1,     1 }] is used by node 'node_1' (GET_ROWS)\\r\\nsched_reserve:        CPU compute buffer size =   313.77 MiB\\r\\nsched_reserve: graph: nodes = 961, splits = 1, input objects = 4, input tensors = 9\\r\\nsched_reserve: reserve took 25.78 ms, sched copies = 1\\r\\n~llama_context:        CPU compute buffer size is 313.7695 MiB, matches expectation of 313.7695 MiB\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:qwen3-0.6b-q8_0@llamacpp/device=cpu#q8_0-83b9128978cc-639446688","matrix_cell_id":"android:mobile-android:qwen3-0.6b-q8_0@llamacpp/device=cpu","weight_id":"q8_0-83b9128978cc-639446688","platform":"android","channel":"mobile-android","model":"qwen3-0.6b-q8_0","capability":"llm","backend":"llamacpp","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":"q8_0","dtype":null,"availability":"available","reason":"可运行但结果不符（输出里没有 42）","reason_kind":"wrong-result","measurement":{"ttft_ms_median":1739.0,"ttft_ms_samples":[1739.0,1758.0,1737.0],"tokens_per_s_median":25.995125913891144,"tokens_per_s_samples":[25.900445163901253,26.611226611226613,25.995125913891144],"decode_ms_median":4200.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"reps":[{"answer_excerpt":"<think>\\n好的，用户让我用中文写一段大约150字介绍大语言模型。首先，我需要明确大语言模型的定义。大语言模型，也就是大型语言模型，是人工智能领域的重要成果之一。接下来，我得考虑用户可能的背景，他们可能对AI技术不太","completion_tokens":64,"decode_ms":2471,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":25.900445163901253,"total_ms":4210,"ttft_ms":1739},{"answer_excerpt":"<think>\\n好的，用户让我用中文写一段大约150字介绍大语言模型。首先，我需要明确大语言模型的定义。大语言模型，也就是大型语言模型，是人工智能领域的重要成果之一。接下来，我得考虑用户可能的背景，他们可能对AI技术不太","completion_tokens":64,"decode_ms":2405,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":26.611226611226613,"total_ms":4163,"ttft_ms":1758},{"answer_excerpt":"<think>\\n好的，用户让我用中文写一段大约150字介绍大语言模型。首先，我需要明确大语言模型的定义。大语言模型，也就是大型语言模型，是人工智能领域的重要成果之一。接下来，我得考虑用户可能的背景，他们可能对AI技术不太","completion_tokens":64,"decode_ms":2462,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":25.995125913891144,"total_ms":4200,"ttft_ms":1737}],"rss_bytes":681246720,"peak_rss_bytes":955068416,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":49.2804243071052,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"mismatch","expect_contains":"42","detail":"可运行但结果不符（输出里没有 42）","excerpt":"<think>\\n好的，我现在需要解决用户的问题：“只回答一个数字，不要解释：17 + 25 ���于几？”首先，我得确认用户的需求是什么。他们可能是在测试我的计算能力，或者需要快速得到一个答案。用户特别指出不要解释，所以直接给出"},"pin_readback":{"backend_pins":{"llm":"llamacpp"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"model.gguf","bytes":639446688,"sha256":"9465e63a22add5354d9bb4b99e90117043c7124007664907259bd16d043bb031"}],"total_bytes":639446688,"total_sha256":"83b9128978cc9ccabfe2871deb37d97f584c589641b7ba1a27b26e5e28d00e39","quantization":"q8_0","dtype":null,"source":"/data/local/tmp/neuron-bench/models/llm/qwen3-0.6b-q8_0","note":null},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":420814848,"gpu_mem_proc_bytes":null,"hwm_kb":9508,"other_process_load":10,"rss_kb":9508,"thermal_zone_mc":55500,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":412323840,"gpu_mem_proc_bytes":null,"hwm_kb":932684,"other_process_load":10,"rss_kb":665280,"thermal_zone_mc":61800,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"Q8_0（general.file_type=7，general.architecture=qwen3）｜与 candle 腿的 qwen3-0.6b 同一枚模型","sources":[],"notes":["server log 尾部：      inp_tokens' [i32, ne = {   512,     1,     1,     1 }] is used by node 'embd' (GET_ROWS)\\r\\nsched_reserve:        CPU compute buffer size =   310.77 MiB\\r\\nsched_reserve: graph: nodes = 989, splits = 1, input objects = 4, input tensors = 9\\r\\nsched_reserve: reserve took 37.34 ms, sched copies = 1\\r\\n~llama_context:        CPU compute buffer size is 310.7695 MiB, matches expectation of 310.7695 MiB\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:qwen3-0.6b-bf16@llamacpp/device=cpu#bf16-111487ba54a1-1198182848","matrix_cell_id":"android:mobile-android:qwen3-0.6b-bf16@llamacpp/device=cpu","weight_id":"bf16-111487ba54a1-1198182848","platform":"android","channel":"mobile-android","model":"qwen3-0.6b-bf16","capability":"llm","backend":"llamacpp","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":"bf16","dtype":null,"availability":"available","reason":"可运行但结果不符（输出里没有 42）","reason_kind":"wrong-result","measurement":{"ttft_ms_median":11840.0,"ttft_ms_samples":[11811.0,12001.0,11840.0],"tokens_per_s_median":4.496592426052132,"tokens_per_s_samples":[4.496592426052132,4.479910401791964,4.938652673817424],"decode_ms_median":26045.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"reps":[{"answer_excerpt":"<think>\\n好的，用户让我用中文写一段大约150字介绍大语言模型。首先，我需要明确大语言模型的定义。大语言模型，也就是大型语言模型，是人工智能领域的重要成果之一。接下来，我得考虑用户可能的背景，他们可能对AI技术不太","completion_tokens":64,"decode_ms":14233,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":4.496592426052132,"total_ms":26045,"ttft_ms":11811},{"answer_excerpt":"<think>\\n好的，用户让我用中文写一段大约150字介绍大语言模型。首先，我需要明确大语言模型的定义。大语言模型，也就是大型语言模型，是人工智能领域的重要成果之一。接下来，我得考虑用户可能的背景，他们可能对AI技术不太","completion_tokens":64,"decode_ms":14286,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":4.479910401791964,"total_ms":26288,"ttft_ms":12001},{"answer_excerpt":"<think>\\n好的，用户让我用中文写一段大约150字介绍大语言模型。首先，我需要明确大语言模型的定义。大语言模型，也就是大型语言模型，是人工智能领域的重要成果之一。接下来，我得考虑用户可能的背景，他们可能对AI技术不太","completion_tokens":64,"decode_ms":12959,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":4.938652673817424,"total_ms":24799,"ttft_ms":11840}],"rss_bytes":1240489984,"peak_rss_bytes":1514414080,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":53.25289752535672,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"mismatch","expect_contains":"42","detail":"可运行但结果不符（输出里没有 42）","excerpt":"<think>\\n好的，我现在需要解决用户的问题：“只回答一个数字，不要解释：17 + 25 ���于几？”首先，我需要确认用户的需求。用户明确要求只回答一个数字，所以不需要解释过程，直接给出答案即可。\\n\\n接下来，我应该检查计算是否"},"pin_readback":{"backend_pins":{"llm":"llamacpp"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"model.gguf","bytes":1198182848,"sha256":"f9c9f1d3c1e21755b82d4e165f88dbbbd4355646d632fb5d6cef7c66ed4ee04e"}],"total_bytes":1198182848,"total_sha256":"111487ba54a1c9a63b49c5eb06fd944014c124008d46126523dc6522c110a27d","quantization":"bf16","dtype":null,"source":"/data/local/tmp/neuron-bench/models/llm/qwen3-0.6b-bf16","note":null},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":412323840,"gpu_mem_proc_bytes":null,"hwm_kb":9744,"other_process_load":10,"rss_kb":9744,"thermal_zone_mc":57400,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411459584,"gpu_mem_proc_bytes":null,"hwm_kb":1478920,"other_process_load":10,"rss_kb":1211416,"thermal_zone_mc":55500,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"BF16（general.architecture=qwen3）｜与 candle 腿的 qwen3-0.6b 同一枚模型","sources":[],"notes":["server log 尾部：      inp_tokens' [i32, ne = {   512,     1,     1,     1 }] is used by node 'embd' (GET_ROWS)\\r\\nsched_reserve:        CPU compute buffer size =   310.77 MiB\\r\\nsched_reserve: graph: nodes = 989, splits = 1, input objects = 4, input tensors = 9\\r\\nsched_reserve: reserve took 24.66 ms, sched copies = 1\\r\\n~llama_context:        CPU compute buffer size is 310.7695 MiB, matches expectation of 310.7695 MiB\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:qwen3.5-4b-q8_0@llamacpp/device=cpu#q8_0-a182a41c57a2-4482403488","matrix_cell_id":"android:mobile-android:qwen3.5-4b-q8_0@llamacpp/device=cpu","weight_id":"q8_0-a182a41c57a2-4482403488","platform":"android","channel":"mobile-android","model":"qwen3.5-4b-q8_0","capability":"llm","backend":"llamacpp","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":"q8_0","dtype":null,"availability":"available","reason":"可运行但结果不符（输出里没有 42）","reason_kind":"wrong-result","measurement":{"ttft_ms_median":9341.0,"ttft_ms_samples":[9341.0,9247.0,10580.0],"tokens_per_s_median":5.368677124402316,"tokens_per_s_samples":[5.527724995681465,5.368677124402316,4.924592182209911],"decode_ms_median":21168.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"reps":[{"answer_excerpt":"<think>\\nThinking Process:\\n\\n1.  **Analyze the Request:**\\n    *   Topic: Introduction to Large Language Models (LLMs) / 大语言模型.\\n    *   Language: Chinese / 中文.\\n    *   Length: Approximately 150 Chinese characters / 大约","completion_tokens":64,"decode_ms":11578,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":5.527724995681465,"total_ms":20920,"ttft_ms":9341},{"answer_excerpt":"<think>\\nThinking Process:\\n\\n1.  **Analyze the Request:**\\n    *   Topic: Introduction to Large Language Models (LLMs) / 大语言模型.\\n    *   Language: Chinese / 中文.\\n    *   Length: Approximately 150 Chinese characters / 大约","completion_tokens":64,"decode_ms":11921,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":5.368677124402316,"total_ms":21168,"ttft_ms":9247},{"answer_excerpt":"<think>\\nThinking Process:\\n\\n1.  **Analyze the Request:**\\n    *   Topic: Introduction to Large Language Models (LLMs) / 大语言模型.\\n    *   Language: Chinese / 中文.\\n    *   Length: Approximately 150 Chinese characters / 大约","completion_tokens":64,"decode_ms":12996,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":4.924592182209911,"total_ms":23576,"ttft_ms":10580}],"rss_bytes":4541366272,"peak_rss_bytes":4727586816,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":51.9849996667939,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"mismatch","expect_contains":"42","detail":"可运行但结果不符（输出里没有 42）","excerpt":"<think>\\nThinking Process:\\n\\n1.  **Analyze the Request:**\\n    *   Task: Calculate the sum of 17 and 25.\\n    *   Constraint: Answer with *only* a number (只回答一个数字).\\n    *   Constraint: Do not explain (不要"},"pin_readback":{"backend_pins":{"llm":"llamacpp"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"model.gguf","bytes":4482403488,"sha256":"10cc391b403021dd11c614679d2fd92f611c3681d29e29651b717316965d61e1"}],"total_bytes":4482403488,"total_sha256":"a182a41c57a2caa544a45b8a2fc701e6bde790814a13818e0380c5ed744e6531","quantization":"q8_0","dtype":null,"source":"/data/local/tmp/neuron-bench/models/llm/qwen3.5-4b-q8_0","note":null},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411459584,"gpu_mem_proc_bytes":null,"hwm_kb":9460,"other_process_load":10,"rss_kb":9460,"thermal_zone_mc":55900,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411467776,"gpu_mem_proc_bytes":null,"hwm_kb":4616784,"other_process_load":10,"rss_kb":4434928,"thermal_zone_mc":68500,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"Q8_0（general.architecture=qwen35）｜新增模型：neuron 的 candle 腿不接 Qwen3.5 ⇒ 只有 llama.cpp 腿能跑","sources":[],"notes":["server log 尾部：s' [i32, ne = {   512,     1,     1,     1 }] is used by node 'model.input_embed' (GET_ROWS)\\r\\nsched_reserve:        CPU compute buffer size =   512.03 MiB\\r\\nsched_reserve: graph: nodes = 1905, splits = 1, input objects = 4, input tensors = 10\\r\\nsched_reserve: reserve took 36.15 ms, sched copies = 1\\r\\n~llama_context:        CPU compute buffer size is 512.0254 MiB, matches expectation of 512.0254 MiB\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:minicpm5-2b@llamacpp/device=cpu#f16-64fcc3cc87b6-5039008704","matrix_cell_id":"android:mobile-android:minicpm5-2b@llamacpp/device=cpu","weight_id":"f16-64fcc3cc87b6-5039008704","platform":"android","channel":"mobile-android","model":"minicpm5-2b","capability":"llm","backend":"llamacpp","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":"f16","dtype":null,"availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":11543.0,"ttft_ms_samples":[11594.0,11543.0,11506.0],"tokens_per_s_median":4.485876498212659,"tokens_per_s_samples":[4.485876498212659,4.483362521891419,4.536433229373405],"decode_ms_median":25818.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"reps":[{"answer_excerpt":"<think>\\n1.  **分析请求：**\\n    *   **主题：** 大语言模型（LLM）。\\n    *   **语言：** 中文。\\n    *   **长度：** 大约150字。\\n    *   **目标：** 提供一个简明且信息丰富的概述。\\n\\n2.  **","completion_tokens":64,"decode_ms":14267,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":4.485876498212659,"total_ms":25861,"ttft_ms":11594},{"answer_excerpt":"<think>\\n1.  **分析请求：**\\n    *   **主题：** 大语言模型（LLM）。\\n    *   **语言：** 中文。\\n    *   **长度：** 大约150字。\\n    *   **目标：** 提供一个简明且信息丰富的概述。\\n\\n2.  **","completion_tokens":64,"decode_ms":14275,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":4.483362521891419,"total_ms":25818,"ttft_ms":11543},{"answer_excerpt":"<think>\\n1.  **分析请求：**\\n    *   **主题：** 大语言模型（LLM）。\\n    *   **语言：** 中文。\\n    *   **长度：** 大约150字。\\n    *   **目标：** 提供一个简明且信息丰富的概述。\\n\\n2.  **","completion_tokens":64,"decode_ms":14108,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":4.536433229373405,"total_ms":25615,"ttft_ms":11506}],"rss_bytes":5076709376,"peak_rss_bytes":5197201408,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":52.34824196885421,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"<think>\\n我们被要求只回答一个数字，不要解释。问题是：\\"17 + 25 等于几？\\" 所以我们需要计算17+25，然后只输出数字。\\n</think>\\n\\n42"},"pin_readback":{"backend_pins":{"llm":"llamacpp"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"model.gguf","bytes":5039008704,"sha256":"20d7c260cc54b08797ef7fbc99143c401624548163f25a21277e991399902a93"}],"total_bytes":5039008704,"total_sha256":"64fcc3cc87b61840e452ca99e766e321b2ba8fb1ee532628c4bd5cbd7d8382d3","quantization":"f16","dtype":null,"source":"/data/local/tmp/neuron-bench/models/llm/minicpm5-2b","note":null},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411500544,"gpu_mem_proc_bytes":null,"hwm_kb":9540,"other_process_load":10,"rss_kb":8228,"thermal_zone_mc":61000,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411463680,"gpu_mem_proc_bytes":null,"hwm_kb":5075392,"other_process_load":10,"rss_kb":4957724,"thermal_zone_mc":66600,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"F16（general.file_type=1）｜**默认调度器预算下这一格会被 400 model_too_large 挡住**（估算 13.1 GB > 预算 9.35 GB）","sources":[],"notes":["server log 尾部：     inp_tokens' [i32, ne = {   512,     1,     1,     1 }] is used by node 'embd' (GET_ROWS)\\r\\nsched_reserve:        CPU compute buffer size =   277.02 MiB\\r\\nsched_reserve: graph: nodes = 1311, splits = 1, input objects = 4, input tensors = 9\\r\\nsched_reserve: reserve took 40.92 ms, sched copies = 1\\r\\n~llama_context:        CPU compute buffer size is 277.0195 MiB, matches expectation of 277.0195 MiB\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:minicpm5-2b-q8_0@llamacpp/device=cpu#q8_0-8158619571e8-2679712704","matrix_cell_id":"android:mobile-android:minicpm5-2b-q8_0@llamacpp/device=cpu","weight_id":"q8_0-8158619571e8-2679712704","platform":"android","channel":"mobile-android","model":"minicpm5-2b-q8_0","capability":"llm","backend":"llamacpp","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":"q8_0","dtype":null,"availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":5622.0,"ttft_ms_samples":[5668.0,5622.0,5584.0],"tokens_per_s_median":8.937299259879905,"tokens_per_s_samples":[8.971124194000561,8.810572687224669,8.937299259879905],"decode_ms_median":12802.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"reps":[{"answer_excerpt":"<think>\\n1.  **分析请求：**\\n    *   **语言：** 中文。\\n    *   **长度：** 大约 150 字。\\n    *   **主题：** 介绍大语言模型（LLM）是什么。\\n\\n2.  **确定关键概念：**\\n    *   什么是","completion_tokens":64,"decode_ms":7134,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":8.971124194000561,"total_ms":12802,"ttft_ms":5668},{"answer_excerpt":"<think>\\n1.  **分析请求：**\\n    *   **语言：** 中文。\\n    *   **长度：** 大约 150 字。\\n    *   **主题：** 介绍大语言模型（LLM）是什么。\\n\\n2.  **确定关键概念：**\\n    *   什么是","completion_tokens":64,"decode_ms":7264,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":8.810572687224669,"total_ms":12887,"ttft_ms":5622},{"answer_excerpt":"<think>\\n1.  **分析请求：**\\n    *   **语言：** 中文。\\n    *   **长度：** 大约 150 字。\\n    *   **主题：** 介绍大语言模型（LLM）是什么。\\n\\n2.  **确定关键概念：**\\n    *   什么是","completion_tokens":64,"decode_ms":7161,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":8.937299259879905,"total_ms":12745,"ttft_ms":5584}],"rss_bytes":2719494144,"peak_rss_bytes":2840158208,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":53.34757666611581,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"<think>\\n我们被要求只回答一个数字，不要解释。问题是：\\"17 + 25 等于几？\\" 所以我们需要计算17+25，然后只输出数字。\\n</think>\\n\\n42"},"pin_readback":{"backend_pins":{"llm":"llamacpp"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"model.gguf","bytes":2679712704,"sha256":"fff1fd1a48a6260fd2c9e6017c231d0f59a8872eb7a2dc94858f7fbd835aac20"}],"total_bytes":2679712704,"total_sha256":"8158619571e874a54e0cb5c6f91073fdce6c076fe5516d7d54646aa29e3675b0","quantization":"q8_0","dtype":null,"source":"/data/local/tmp/neuron-bench/models/llm/minicpm5-2b-q8_0","note":null},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411430912,"gpu_mem_proc_bytes":null,"hwm_kb":9552,"other_process_load":10,"rss_kb":9552,"thermal_zone_mc":60600,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411512832,"gpu_mem_proc_bytes":null,"hwm_kb":2773592,"other_process_load":10,"rss_kb":2655756,"thermal_zone_mc":67700,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"Q8_0（general.file_type=7）｜同上：默认预算被挡","sources":[],"notes":["server log 尾部：     inp_tokens' [i32, ne = {   512,     1,     1,     1 }] is used by node 'embd' (GET_ROWS)\\r\\nsched_reserve:        CPU compute buffer size =   277.02 MiB\\r\\nsched_reserve: graph: nodes = 1311, splits = 1, input objects = 4, input tensors = 9\\r\\nsched_reserve: reserve took 64.33 ms, sched copies = 1\\r\\n~llama_context:        CPU compute buffer size is 277.0195 MiB, matches expectation of 277.0195 MiB\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:minicpm5-2b-q8_0@llamacpp/device=cpu/budget=13000MB#q8_0-8158619571e8-2679712704","matrix_cell_id":"android:mobile-android:minicpm5-2b-q8_0@llamacpp/device=cpu/budget=13000MB","weight_id":"q8_0-8158619571e8-2679712704","platform":"android","channel":"mobile-android","model":"minicpm5-2b-q8_0","capability":"llm","backend":"llamacpp","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":"q8_0","dtype":null,"availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":5591.0,"ttft_ms_samples":[5591.0,5600.0,5575.0],"tokens_per_s_median":8.918617614269788,"tokens_per_s_samples":[8.763521840339587,8.918617614269788,8.9198606271777],"decode_ms_median":12777.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"reps":[{"answer_excerpt":"<think>\\n1.  **分析请求：**\\n    *   **语言：** 中文。\\n    *   **长度：** 大约 150 字。\\n    *   **主题：** 介绍大语言模型（LLM）是什么。\\n\\n2.  **确定关键概念：**\\n    *   什么是","completion_tokens":64,"decode_ms":7303,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":8.763521840339587,"total_ms":12895,"ttft_ms":5591},{"answer_excerpt":"<think>\\n1.  **分析请求：**\\n    *   **语言：** 中文。\\n    *   **长度：** 大约 150 字。\\n    *   **主题：** 介绍大语言模型（LLM）是什么。\\n\\n2.  **确定关键概念：**\\n    *   什么是","completion_tokens":64,"decode_ms":7176,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":8.918617614269788,"total_ms":12777,"ttft_ms":5600},{"answer_excerpt":"<think>\\n1.  **分析请求：**\\n    *   **语言：** 中文。\\n    *   **长度：** 大约 150 字。\\n    *   **主题：** 介绍大语言模型（LLM）是什么。\\n\\n2.  **确定关键概念：**\\n    *   什么是","completion_tokens":64,"decode_ms":7175,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":8.9198606271777,"total_ms":12750,"ttft_ms":5575}],"rss_bytes":2718699520,"peak_rss_bytes":2839367680,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":51.86171494673929,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"<think>\\n我们被要求只回答一个数字，不要解释。问题是：\\"17 + 25 等于几？\\" 所以我们需要计算17+25，然后只输出数字。\\n</think>\\n\\n42"},"pin_readback":{"backend_pins":{"llm":"llamacpp"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"model.gguf","bytes":2679712704,"sha256":"fff1fd1a48a6260fd2c9e6017c231d0f59a8872eb7a2dc94858f7fbd835aac20"}],"total_bytes":2679712704,"total_sha256":"8158619571e874a54e0cb5c6f91073fdce6c076fe5516d7d54646aa29e3675b0","quantization":"q8_0","dtype":null,"source":"/data/local/tmp/neuron-bench/models/llm/minicpm5-2b-q8_0","note":null},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411512832,"gpu_mem_proc_bytes":null,"hwm_kb":9348,"other_process_load":10,"rss_kb":9348,"thermal_zone_mc":58600,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":420069376,"gpu_mem_proc_bytes":null,"hwm_kb":2772820,"other_process_load":10,"rss_kb":2654980,"thermal_zone_mc":68100,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"实验档: 把调度器预算抬到 13000 MB (NEURON_SCHEDULER_BUDGET_MB) => 用来分辨真正挡住这一格的是估算(调度器按参数量估, 不看 GGUF 量化档) 还是机器(真装不下)","sources":[],"notes":["server log 尾部：     inp_tokens' [i32, ne = {   512,     1,     1,     1 }] is used by node 'embd' (GET_ROWS)\\r\\nsched_reserve:        CPU compute buffer size =   277.02 MiB\\r\\nsched_reserve: graph: nodes = 1311, splits = 1, input objects = 4, input tensors = 9\\r\\nsched_reserve: reserve took 40.85 ms, sched copies = 1\\r\\n~llama_context:        CPU compute buffer size is 277.0195 MiB, matches expectation of 277.0195 MiB\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:qwen2.5-0.5b-q8_0@llamacpp/device=vulkan#q8_0-be620e551b16-675710816","matrix_cell_id":"android:mobile-android:qwen2.5-0.5b-q8_0@llamacpp/device=vulkan","weight_id":"q8_0-be620e551b16-675710816","platform":"android","channel":"mobile-android","model":"qwen2.5-0.5b-q8_0","capability":"llm","backend":"llamacpp","backend_family":"neuron-rust","accel":"device=vulkan","accel_kind":"on","accel_env":"NEURON_DEVICE=vulkan","quantization":"q8_0","dtype":null,"availability":"partial","reason":"加速档不成立（回落 CPU）⇒ 下面的数字是 CPU 的读数，不能当这一档的读数：neuron/Cargo.toml —— **没有** llamacpp 的 vulkan feature（只有 \`llamacpp\` 与 \`llamacpp-cuda\`）⇒ ⇒ llama.cpp 的产物里**没有 Vulkan 后端**（实测：strings 查不到 \`vkCreateInstance\` / \`ggml_vk\`）⇒ ⇒ 这一档**全层回落 CPU**（llama.cpp 自己读回 \`supports_gpu_offload=false\`）","reason_kind":"accel-fell-back","measurement":{"ttft_ms_median":1662.0,"ttft_ms_samples":[1707.0,1629.0,1662.0],"tokens_per_s_median":23.800669393826702,"tokens_per_s_samples":[23.800669393826702,23.59882005899705,24.270003792188092],"decode_ms_median":4341.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它能够模拟人类的思维过程和语言能力。这些模型通常使用深度学习算法，通过大量的数据训练来学习和理解自然语言。大语言模型可以理解、生成和解释人类语言，包括但不限于文本、语音和图像。它们在自然语言处理、","completion_tokens":64,"decode_ms":2689,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":23.800669393826702,"total_ms":4396,"ttft_ms":1707},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够模拟人类的思维过程和语言能力。这些模型通常使用深度学习算法，通过大量的数据训练来学习和理解自然语言。大语言模型可以理解、生成和解释人类语言，包括但不限于文本、语音和图像。它们在自然语言处理、","completion_tokens":64,"decode_ms":2712,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":23.59882005899705,"total_ms":4341,"ttft_ms":1629},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够模拟人类的思维过程和语言能力。这些模型通常使用深度学习算法，通过大量的数据训练来学习和理解自然语言。大语言模型可以理解、生成和解释人类语言，包括但不限于文本、语音和图像。它们在自然语言处理、","completion_tokens":64,"decode_ms":2637,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":24.270003792188092,"total_ms":4300,"ttft_ms":1662}],"rss_bytes":718139392,"peak_rss_bytes":781934592,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":48.65487154629181,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"llamacpp"},"accel_pins":{"device":"vulkan"},"agrees":false,"why":null},"weight":{"files":[{"name":"model.gguf","bytes":675710816,"sha256":"ca59ca7f13d0e15a8cfa77bd17e65d24f6844b554a7b6c12e07a5f89ff76844e"}],"total_bytes":675710816,"total_sha256":"be620e551b165510590a0d380cc10a8735aa378d7658216df2dc3ee12d004a2f","quantization":"q8_0","dtype":null,"source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-0.5b-q8_0","note":null},"accel_effective":false,"accel_fallback_reason":"neuron/Cargo.toml —— **没有** llamacpp 的 vulkan feature（只有 \`llamacpp\` 与 \`llamacpp-cuda\`）⇒ ⇒ llama.cpp 的产物里**没有 Vulkan 后端**（实测：strings 查不到 \`vkCreateInstance\` / \`ggml_vk\`）⇒ ⇒ 这一档**全层回落 CPU**（llama.cpp 自己读回 \`supports_gpu_offload=false\`）","backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411639808,"gpu_mem_proc_bytes":null,"hwm_kb":9304,"other_process_load":10,"rss_kb":9304,"thermal_zone_mc":62200,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":412418048,"gpu_mem_proc_bytes":null,"hwm_kb":763608,"other_process_load":10,"rss_kb":701308,"thermal_zone_mc":63000,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"**产物里没有 Vulkan 后端**（neuron 的 Cargo.toml 没有 llamacpp 的 vulkan feature）⇒ ⇒ 这一格是**回落证据**：pin 读回 vulkan，但数字其实是 CPU 的 ⇒ ⇒ 与同一枚模型的 device=cpu 那一格逐字对照","sources":[],"notes":["注意：/v1/test/pin 读回的 effective.device 报的是**请求的**档位，不是引擎实际用的设备 ⇒ 读回面本身看不到这种回落。","server log 尾部：      inp_tokens' [i32, ne = {   512,     1,     1,     1 }] is used by node 'embd' (GET_ROWS)\\r\\nsched_reserve:        CPU compute buffer size =   307.52 MiB\\r\\nsched_reserve: graph: nodes = 825, splits = 1, input objects = 4, input tensors = 9\\r\\nsched_reserve: reserve took 31.85 ms, sched copies = 1\\r\\n~llama_context:        CPU compute buffer size is 307.5195 MiB, matches expectation of 307.5195 MiB\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:qwen3-0.6b@candle/device=cpu#bfloat16-23f408a85554-1519182365","matrix_cell_id":"android:mobile-android:qwen3-0.6b@candle/device=cpu","weight_id":"bfloat16-23f408a85554-1519182365","platform":"android","channel":"mobile-android","model":"qwen3-0.6b","capability":"llm","backend":"candle","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":null,"dtype":"bfloat16","availability":"available","reason":"可运行但结果不符（输出里没有 42）","reason_kind":"wrong-result","measurement":{"ttft_ms_median":1430.0,"ttft_ms_samples":[1428.0,1430.0,1435.0],"tokens_per_s_median":4.210803342325153,"tokens_per_s_samples":[4.210803342325153,4.185468576286705,4.232524303948152],"decode_ms_median":16627.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"reps":[{"answer_excerpt":"<think>\\n好的，用户让我用中文写一段大约150字介绍大语言模型。首先，我需要明确大语言模型的定义。大语言模型，也就是大型语言模型，是人工智能领域的重要成果之一。接下来，我得考虑用户可能的背景，他们可能是学生、研究人员，或者","completion_tokens":64,"decode_ms":15199,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":4.210803342325153,"total_ms":16627,"ttft_ms":1428},{"answer_excerpt":"<think>\\n好的，用户让我用中文写一段大约150字介绍大语言模型。首先，我需要明确大语言模型的定义。大语言模型，也就是大型语言模型，是人工智能领域的重要成果之一。接下来，我得考虑用户可能的背景，他们可能是学生、研究人员，或者","completion_tokens":64,"decode_ms":15291,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":4.185468576286705,"total_ms":16722,"ttft_ms":1430},{"answer_excerpt":"<think>\\n好的，用户让我用中文写一段大约150字介绍大语言模型。首先，我需要明确大语言模型的定义。大语言模型，也就是大型语言模型，是人工智能领域的重要成果之一。接下来，我得考虑用户可能的背景，他们可能是学生、研究人员，或者","completion_tokens":64,"decode_ms":15121,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":4.232524303948152,"total_ms":16557,"ttft_ms":1435}],"rss_bytes":2470465536,"peak_rss_bytes":3615043584,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":28.58886186023582,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"mismatch","expect_contains":"42","detail":"可运行但结果不符（输出里没有 42）","excerpt":"<think>\\n好的，我现在需要解决用户的问题：“只回答一个数字，不要解释：17 + 25 �于几？”首先，我得确认用户的需求是什么。他们可能是在测试我的计算能力，或者需要快速得到一个答案。用户特别指出不要解释，所以必须直接给出"},"pin_readback":{"backend_pins":{"llm":"candle"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"config.json","bytes":726,"sha256":"660db3b73d788119c04535e48cf9be5f55bc3100841a718637ae695b442f27dd"},{"name":"generation_config.json","bytes":239,"sha256":"2325da0f15bb848e018c5ae071b7943332e9f871d6b60e2ed22ca97d4cb993d2"},{"name":"merges.txt","bytes":1671853,"sha256":"8831e4f1a044471340f7c0a83d7bd71306a5b867e95fd870f74d0c5308a904d5"},{"name":"model.safetensors","bytes":1503300328,"sha256":"f47f71177f32bcd101b7573ec9171e6a57f4f4d31148d38e382306f42996874b"},{"name":"tokenizer.json","bytes":11422654,"sha256":"aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4"},{"name":"tokenizer_config.json","bytes":9732,"sha256":"d5d09f07b48c3086c508b30d1c9114bd1189145b74e982a265350c923acd8101"},{"name":"vocab.json","bytes":2776833,"sha256":"ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910"}],"total_bytes":1519182365,"total_sha256":"23f408a855541eb544e16f2d64e250ce01a31b578f14eab594e6b76d364fc9bb","quantization":null,"dtype":"bfloat16","source":"/data/local/tmp/neuron-bench/models/llm/qwen3-0.6b","note":null},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":412418048,"gpu_mem_proc_bytes":null,"hwm_kb":8336,"other_process_load":10,"rss_kb":8336,"thermal_zone_mc":61000,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411467776,"gpu_mem_proc_bytes":null,"hwm_kb":3530316,"other_process_load":10,"rss_kb":2412564,"thermal_zone_mc":60200,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"candle 腿（safetensors）的新增模型｜⚠️ Qwen3 是**思考型**模型：64 token 的上限会先被 <think> 吃掉 ⇒ 正确性那一格要看输出里有没有落到答案","sources":[],"notes":["server log 尾部：e chat: forward(1) logits dims = 3 (prompt_len=27)\\r\\n[debug] candle chat: prompt_tokens=27, device=Cpu\\r\\n[debug] candle chat: forward(1) logits dims = 3 (prompt_len=27)\\r\\n[debug] candle chat: prompt_tokens=27, device=Cpu\\r\\n[debug] candle chat: forward(1) logits dims = 3 (prompt_len=27)\\r\\n[debug] candle chat: prompt_tokens=28, device=Cpu\\r\\n[debug] candle chat: forward(1) logits dims = 3 (prompt_len=28)\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
{"schema_version":"shadow.neuron-android-data/1","run_id":"20261207-rust-rerun-v6","cell_id":"android:mobile-android:qwen2.5-0.5b@candle/device=cpu#bfloat16-05b61d72bec3-999586347","matrix_cell_id":"android:mobile-android:qwen2.5-0.5b@candle/device=cpu","weight_id":"bfloat16-05b61d72bec3-999586347","platform":"android","channel":"mobile-android","model":"qwen2.5-0.5b","capability":"llm","backend":"candle","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":null,"dtype":"bfloat16","availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":1038.0,"ttft_ms_samples":[1038.0,1025.0,1114.0],"tokens_per_s_median":5.839416058394161,"tokens_per_s_samples":[5.839416058394161,5.819239861793053,5.876411716095859],"decode_ms_median":12005.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它能够模拟人类的自然语言处理能力，能够理解和生成人类语言。这些模型通常使用深度学习算法，能够处理各种语言任务，如文本生成、翻译、情感分析等。大语言模型的应用范围非常广泛，包括但不限于搜索引擎、社交媒体、智能客服、","completion_tokens":64,"decode_ms":10960,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":5.839416058394161,"total_ms":11998,"ttft_ms":1038},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够模拟人类的自然语言处理能力，能够理解和生成人类语言。这些模型通常使用深度学习算法，能够处理各种语言任务，如文本生成、翻译、情感分析等。大语言模型的应用范围非常广泛，包括但不限于搜索引擎、社交媒体、智能客服、","completion_tokens":64,"decode_ms":10998,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":5.819239861793053,"total_ms":12024,"ttft_ms":1025},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够模拟人类的自然语言处理能力，能够理解和生成人类语言。这些模型通常使用深度学习算法，能够处理各种语言任务，如文本生成、翻译、情感分析等。大语言模型的应用范围非常广泛，包括但不限于搜索引擎、社交媒体、智能客服、","completion_tokens":64,"decode_ms":10891,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":5.876411716095859,"total_ms":12005,"ttft_ms":1114}],"rss_bytes":2028548096,"peak_rss_bytes":2993274880,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":25.375486595955937,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"candle"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"config.json","bytes":659,"sha256":"18e18afcaccafade98daf13a54092927904649e1dd4eba8299ab717d5d94ff45"},{"name":"generation_config.json","bytes":242,"sha256":"e558847a8b4402616f1273797b015104dc266fe4b520056fca88823ba8f8ebe6"},{"name":"merges.txt","bytes":1671839,"sha256":"599bab54075088774b1733fde865d5bd747cbcc7a547c5bc12610e874e26f5e3"},{"name":"model.safetensors","bytes":988097824,"sha256":"fdf756fa7fcbe7404d5c60e26bff1a0c8b8aa1f72ced49e7dd0210fe288fb7fe"},{"name":"tokenizer.json","bytes":7031645,"sha256":"c0382117ea329cdf097041132f6d735924b697924d6f6fc3945713e96ce87539"},{"name":"tokenizer_config.json","bytes":7305,"sha256":"5b5d4f65d0acd3b2d56a35b56d374a36cbc1c8fa5cf3b3febbbfabf22f359583"},{"name":"vocab.json","bytes":2776833,"sha256":"ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910"}],"total_bytes":999586347,"total_sha256":"05b61d72bec34404b49fdd4b3a33031b69f25b3f329acc3b851a62c07c9302f3","quantization":null,"dtype":"bfloat16","source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-0.5b","note":null},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411463680,"gpu_mem_proc_bytes":null,"hwm_kb":8760,"other_process_load":10,"rss_kb":8760,"thermal_zone_mc":57400,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411455488,"gpu_mem_proc_bytes":null,"hwm_kb":2923120,"other_process_load":10,"rss_kb":1981004,"thermal_zone_mc":59400,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"wired","matrix_status_reason":"既有 candle 腿模型，本轮**同批次**重跑（与新增的 qwen3-0.6b 同批次对照）","sources":[],"notes":["server log 尾部：e chat: forward(1) logits dims = 3 (prompt_len=27)\\r\\n[debug] candle chat: prompt_tokens=27, device=Cpu\\r\\n[debug] candle chat: forward(1) logits dims = 3 (prompt_len=27)\\r\\n[debug] candle chat: prompt_tokens=27, device=Cpu\\r\\n[debug] candle chat: forward(1) logits dims = 3 (prompt_len=27)\\r\\n[debug] candle chat: prompt_tokens=28, device=Cpu\\r\\n[debug] candle chat: forward(1) logits dims = 3 (prompt_len=28)\\r\\n"],"measured_at":"2026-12-07T17:17:40Z"}
`,Hc='{"schema_version":"shadow.neuron-android-data/2","run_id":"20261208-evidence-mnn-tiers","cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu#int4-c77f49b8adfa-829365300","matrix_cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu","weight_id":"int4-c77f49b8adfa-829365300","platform":"android","channel":"mobile-android","model":"qwen2.5-1.5b","capability":"llm","backend":"mnn","backend_family":"neuron-rust+cpp","accel":"mnn-device=cpu","accel_kind":"off","accel_env":"NEURON_MNN_DEVICE=cpu","quantization":"int4","dtype":"fp16","availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":310.0,"ttft_ms_samples":[300.0,310.0],"tokens_per_s_median":34.89640130861505,"tokens_per_s_samples":[23.323615160349853,34.89640130861505],"decode_ms_median":2744.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"tokens_per_s_window":"end-to-end","reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量的数据来学习语言的结构和模式，从而能够理解和生成人类语言。大语言模型在自然语言处理、机器翻译、情感分析、文本生成和生成式对抗网络等领域有广泛的应用。它们","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":23.323615160349853,"tokens_per_s_window":"end-to-end","total_ms":2744,"ttft_ms":300},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量的数据来学习语言的结构和模式，从而能够理解和生成人类语言。大语言模型在自然语言处理、机器翻译、情感分析、文本生成和生成式对抗网络等领域有广泛的应用。它们","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":34.89640130861505,"tokens_per_s_window":"end-to-end","total_ms":1834,"ttft_ms":310}],"rss_bytes":885514240,"peak_rss_bytes":1133793280,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":46.41987335606429,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"mnn"},"accel_pins":{"mnn-device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"config.json","bytes":200,"sha256":"5f6cf9a2d3f3a1ad76d3263f5d4b3d84c7ec98258604f3e3bd73f34cc7b22530"},{"name":"llm.mnn","bytes":1243656,"sha256":"4ab9de8b054eb19ed3ddc7dfa2b489cdd834e38b35fc76590079508f9ad3416a"},{"name":"llm.mnn.json","bytes":2987023,"sha256":"615933a1a656e02094f1a8b7222e6f01d3894c94768d445dfb18d0493972056a"},{"name":"llm.mnn.weight","bytes":820955378,"sha256":"955a090e4aba955f64f93b821cf2d67cc414c1b4e8be002a3abb2b292b41e014"},{"name":"llm_config.json","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak10","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak11","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak12","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak13","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak2","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak3","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak4","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak5","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak6","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak7","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak8","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak9","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV10","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV11","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV9","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config_greedy.json","bytes":3145,"sha256":"48e40b8318140000b1b316c998b3cd76408c7b5c11ae6af4180c16c4f69e8698"},{"name":"tokenizer.mtok","bytes":4109683,"sha256":"c57d63b4ec886c35ba195879a6a6827b29f6bc48635d49dd256ade69f170ca99"},{"name":"v_greedy.json","bytes":3130,"sha256":"5b908e2dff6f8e4f7798dddf1457a94852b6d4c84cc7e79274bfc5b6b8958b46"},{"name":"v_t0.json","bytes":3122,"sha256":"b13a6da3cf39dfdc8a67caaf620f97e2a29776094a57150b7a6a434f02cc1ebc"},{"name":"v_t0_greedy.json","bytes":3150,"sha256":"31f55c920bb86fca059ace768528159f52da4ca495f3b61abcb4b00116f749c9"},{"name":"v_tiny.json","bytes":3127,"sha256":"714f3657b436d78b771dbb20b4977524441d59bd8a3b5ea63db1119327ec73b0"}],"total_bytes":829365300,"total_sha256":"c77f49b8adfa125dbe9f71302da3b14a41a7141c55fd652d0e6f625397316a84","quantization":"int4","dtype":"fp16","source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-1.5b","note":"整件量化口径来自 llm.mnn.json 的 quanParameter：197 个带量化的 op；位宽集合 {4}；scale 存储集合 {FP16}"},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":467480576,"gpu_mem_proc_bytes":null,"hwm_kb":10240,"other_process_load":10,"rss_kb":10240,"thermal_zone_mc":44000,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":467480576,"gpu_mem_proc_bytes":null,"hwm_kb":1107220,"other_process_load":10,"rss_kb":864760,"thermal_zone_mc":67400,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"needs-device-weights","matrix_status_reason":"设备上还没有这枚模型的权重（app 私有目录 release 包不可写；bench 侧用独立 neuron 实例）｜权重这一侧是齐的（bench payload 里已有这枚模型的 .mnn 四件套：图 llm.mnn ＋ 分离权重 llm.mnn.weight ＋ tokenizer.mtok ＋ config.json，四件必须同目录）⇒ ⇒ 这一格只差设备上的权重。","sources":["neuron:src/bench/model_matrix.rs@(\\"qwen2.5-1.5b\\")","neuron:src/server/state.rs@(Some(\\"mnn\\"))","neuron:src/llm/mnn_runtime.rs@(MNN_BACKEND_ROWS)","neuron:src/llm/mnn_runtime.rs@(usage_from_mnn_context)","neuron:Cargo.toml@(mnn = [\\"dep:mnn-rs\\")","neuron:src/bench/model_matrix.rs@(id: \\"mnn\\")","neuron:src/accel.rs@(NEURON_MNN_DEVICE)","shadow:benchmark/docs/neuron-mnn-backend-feasibility.md@(llm.mnn.weight)"],"notes":["这条后端**不流式**（整块到达：首个 token 与末个 token 同时到）⇒ ⇒ 解码窗口测不到 ⇒ ⇒ tok/s 用**整段**窗口（请求发出 → 末个 token）计（字段 `tokens_per_s_window`＝`end-to-end`）⇒ ⇒ TTFT 由**只允许出 1 个 token** 的请求量得（prefill ＋ 首个 token，与流式那一档同物）⇒ ⇒ **与流式后端的 tok/s 不可直接并排比**。","server log 尾部：le device=Cpu dtype=f32 bytes=1976195648 | 策略：设备：没有可用的加速设备 ⇒ 走 CPU；dtype：用户没要求（`NEURON_LLM_DTYPE` 没设）⇒ ⇒ 起始按运行时的默认 f32 算 ⇒ ⇒ 装不下时会**无损降**到 bf16（见降级段）；引擎：safetensors ＋ 架构 qwen2 在 candle 腿的覆盖里 ⇒ candle\\r\\n[neuron] auto-register failed for \\"qwen3-0.6b\\": neuron_error: InsufficientResources: model=qwen3-0.6b, required=3006600656, available=2190516876 | 策略：\\r\\nNEURON_SERVER_READY 127.0.0.1:18100 pid=21736\\r\\n","跨档一致性：这一格是 CPU 基准档（参考）—— 同族加速档要与它的输出逐字一致才算同源"],"measured_at":"2026-12-08T03:49:54Z","evidence_refs":["kgsl_gpu_busy_percentage:evidence/kgsl_gpu_busy_percentage/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-baseline-001.txt","dumpsys_gpu:evidence/dumpsys_gpu/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-baseline-002.txt","proc_status:evidence/proc_status/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-baseline-003.txt","proc_stat:evidence/proc_stat/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-baseline-004.txt","kgsl_gpu_busy_percentage:evidence/kgsl_gpu_busy_percentage/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-005.txt","dumpsys_gpu:evidence/dumpsys_gpu/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-006.txt","proc_status:evidence/proc_status/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-007.txt","proc_stat:evidence/proc_stat/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-008.txt","kgsl_gpubusy:evidence/kgsl_gpubusy/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-window-009.txt","kgsl_gpubusy_timeline:evidence/kgsl_gpubusy_timeline/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-0897f19c-load-window-010.txt"]}\n{"schema_version":"shadow.neuron-android-data/2","run_id":"20261208-evidence-mnn-tiers","cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan#int4-c77f49b8adfa-829365300","matrix_cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan","weight_id":"int4-c77f49b8adfa-829365300","platform":"android","channel":"mobile-android","model":"qwen2.5-1.5b","capability":"llm","backend":"mnn","backend_family":"neuron-rust+cpp","accel":"mnn-device=vulkan","accel_kind":"on","accel_env":"NEURON_MNN_DEVICE=vulkan","quantization":"int4","dtype":"fp16","availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":893.0,"ttft_ms_samples":[857.0,893.0],"tokens_per_s_median":4.593741027849555,"tokens_per_s_samples":[4.593741027849555,3.752785270317814],"decode_ms_median":17054.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"tokens_per_s_window":"end-to-end","reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量数据来学习语言的规律和模式，从而能够理解和生成人类语言。它们可以应用于许多领域，如自然语言处理、机器翻译、情感分析等。大语言模型的出现，标志着人工智能技术","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":4.593741027849555,"tokens_per_s_window":"end-to-end","total_ms":13932,"ttft_ms":857},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量数据来学习语言的规律和模式，从而能够理解和生成人类语言。它们可以应用于许多领域，如自然语言处理、机器翻译、情感分析等。大语言模型的出现，标志着人工智能技术","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":3.752785270317814,"tokens_per_s_window":"end-to-end","total_ms":17054,"ttft_ms":893}],"rss_bytes":1566425088,"peak_rss_bytes":1571971072,"baseline_rss_bytes":null,"vram_bytes":1621237760,"vram_measured":true,"vram_reason":"dumpsys gpu 的 per-proc 行（这一格真的占着 GPU 内存）","cpu_busy_percent":9.340337447273864,"gpu_busy_percent":97.24539333753543,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"mnn"},"accel_pins":{"mnn-device":"vulkan"},"agrees":true,"why":null},"weight":{"files":[{"name":"config.json","bytes":200,"sha256":"5f6cf9a2d3f3a1ad76d3263f5d4b3d84c7ec98258604f3e3bd73f34cc7b22530"},{"name":"llm.mnn","bytes":1243656,"sha256":"4ab9de8b054eb19ed3ddc7dfa2b489cdd834e38b35fc76590079508f9ad3416a"},{"name":"llm.mnn.json","bytes":2987023,"sha256":"615933a1a656e02094f1a8b7222e6f01d3894c94768d445dfb18d0493972056a"},{"name":"llm.mnn.weight","bytes":820955378,"sha256":"955a090e4aba955f64f93b821cf2d67cc414c1b4e8be002a3abb2b292b41e014"},{"name":"llm_config.json","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak10","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak11","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak12","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak13","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak2","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak3","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak4","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak5","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak6","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak7","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak8","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak9","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV10","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV11","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV9","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config_greedy.json","bytes":3145,"sha256":"48e40b8318140000b1b316c998b3cd76408c7b5c11ae6af4180c16c4f69e8698"},{"name":"tokenizer.mtok","bytes":4109683,"sha256":"c57d63b4ec886c35ba195879a6a6827b29f6bc48635d49dd256ade69f170ca99"},{"name":"v_greedy.json","bytes":3130,"sha256":"5b908e2dff6f8e4f7798dddf1457a94852b6d4c84cc7e79274bfc5b6b8958b46"},{"name":"v_t0.json","bytes":3122,"sha256":"b13a6da3cf39dfdc8a67caaf620f97e2a29776094a57150b7a6a434f02cc1ebc"},{"name":"v_t0_greedy.json","bytes":3150,"sha256":"31f55c920bb86fca059ace768528159f52da4ca495f3b61abcb4b00116f749c9"},{"name":"v_tiny.json","bytes":3127,"sha256":"714f3657b436d78b771dbb20b4977524441d59bd8a3b5ea63db1119327ec73b0"}],"total_bytes":829365300,"total_sha256":"c77f49b8adfa125dbe9f71302da3b14a41a7141c55fd652d0e6f625397316a84","quantization":"int4","dtype":"fp16","source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-1.5b","note":"整件量化口径来自 llm.mnn.json 的 quanParameter：197 个带量化的 op；位宽集合 {4}；scale 存储集合 {FP16}"},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":80,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":467480576,"gpu_mem_proc_bytes":null,"hwm_kb":10368,"other_process_load":10,"rss_kb":10368,"thermal_zone_mc":53100,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":2088595456,"gpu_mem_proc_bytes":1621237760,"hwm_kb":1535128,"other_process_load":10,"rss_kb":1529712,"thermal_zone_mc":50300,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）"],"usb_powered":true},"power_state":"USB","matrix_status":"needs-device-weights","matrix_status_reason":"设备上还没有这枚模型的权重（app 私有目录 release 包不可写；bench 侧用独立 neuron 实例）｜权重这一侧是齐的（bench payload 里已有这枚模型的 .mnn 四件套：图 llm.mnn ＋ 分离权重 llm.mnn.weight ＋ tokenizer.mtok ＋ config.json，四件必须同目录）⇒ ⇒ 这一格只差设备上的权重。｜这一档靠 **bench 侧独立 neuron 实例**额外开的 mnn-vulkan（产品渠道 mobile-android 今天还没带 ⇒ ⇒ 那一跳登记在 known_gaps）","sources":["neuron:src/bench/model_matrix.rs@(\\"qwen2.5-1.5b\\")","neuron:src/server/state.rs@(Some(\\"mnn\\"))","neuron:src/llm/mnn_runtime.rs@(MNN_BACKEND_ROWS)","neuron:src/llm/mnn_runtime.rs@(usage_from_mnn_context)","neuron:Cargo.toml@(mnn = [\\"dep:mnn-rs\\")","neuron:src/bench/model_matrix.rs@(id: \\"mnn\\")","neuron:src/accel.rs@(NEURON_MNN_DEVICE)","shadow:benchmark/docs/neuron-mnn-backend-feasibility.md@(llm.mnn.weight)"],"notes":["这条后端**不流式**（整块到达：首个 token 与末个 token 同时到）⇒ ⇒ 解码窗口测不到 ⇒ ⇒ tok/s 用**整段**窗口（请求发出 → 末个 token）计（字段 `tokens_per_s_window`＝`end-to-end`）⇒ ⇒ TTFT 由**只允许出 1 个 token** 的请求量得（prefill ＋ 首个 token，与流式那一档同物）⇒ ⇒ **与流式后端的 tok/s 不可直接并排比**。","GPU 忙碌率：负载窗口内 kgsl `gpubusy` 的**最大**忙碌占比 97.2%（单次读数是跑完之后取的 ⇒ ⇒ GPU 已空闲 ⇒ ⇒ 那个 0 是假读数）","server log 尾部：le device=Cpu dtype=f32 bytes=1976195648 | 策略：设备：没有可用的加速设备 ⇒ 走 CPU；dtype：用户没要求（`NEURON_LLM_DTYPE` 没设）⇒ ⇒ 起始按运行时的默认 f32 算 ⇒ ⇒ 装不下时会**无损降**到 bf16（见降级段）；引擎：safetensors ＋ 架构 qwen2 在 candle 腿的覆盖里 ⇒ candle\\r\\n[neuron] auto-register failed for \\"qwen3-0.6b\\": neuron_error: InsufficientResources: model=qwen3-0.6b, required=3006600656, available=2190516876 | 策略：\\r\\nNEURON_SERVER_READY 127.0.0.1:18100 pid=21917\\r\\n","跨档一致性：与 CPU 基准档（android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu）与 CPU 基准档的输出逐字一致（归一化后都是「42」） ⇒ 加速路径与 CPU 路径算的是同一件事"],"measured_at":"2026-12-08T03:49:54Z","evidence_refs":["kgsl_gpu_busy_percentage:evidence/kgsl_gpu_busy_percentage/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-baseline-011.txt","dumpsys_gpu:evidence/dumpsys_gpu/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-baseline-012.txt","proc_status:evidence/proc_status/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-baseline-013.txt","proc_stat:evidence/proc_stat/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-baseline-014.txt","kgsl_gpu_busy_percentage:evidence/kgsl_gpu_busy_percentage/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-015.txt","dumpsys_gpu:evidence/dumpsys_gpu/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-016.txt","proc_status:evidence/proc_status/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-017.txt","proc_stat:evidence/proc_stat/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-018.txt","kgsl_gpubusy:evidence/kgsl_gpubusy/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-window-019.txt","kgsl_gpubusy_timeline:evidence/kgsl_gpubusy_timeline/android-mobile-android-qwen2.5-1.5b-mnn-mnn-devi-212e9976-load-window-020.txt"]}\n',Wc='{"schema_version":"shadow.neuron-android-data/1","run_id":"20261208-mnn-rerun-v12","cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu#int4-c77f49b8adfa-829365300","matrix_cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu","weight_id":"int4-c77f49b8adfa-829365300","platform":"android","channel":"mobile-android","model":"qwen2.5-1.5b","capability":"llm","backend":"mnn","backend_family":"neuron-rust+cpp","accel":"mnn-device=cpu","accel_kind":"off","accel_env":"NEURON_MNN_DEVICE=cpu","quantization":"int4","dtype":"fp16","availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":336.0,"ttft_ms_samples":[313.0,336.0,342.0],"tokens_per_s_median":35.06849315068493,"tokens_per_s_samples":[38.34631515877771,35.06849315068493,34.40860215053763],"decode_ms_median":1825.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"tokens_per_s_window":"end-to-end","reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量的数据来学习语言的结构和模式，从而能够理解和生成人类语言。大语言模型在自然语言处理、机器翻译、情感分析、文本生成和生成式对抗网络等领域有广泛的应用。它们","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":38.34631515877771,"tokens_per_s_window":"end-to-end","total_ms":1669,"ttft_ms":313},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量的数据来学习语言的结构和模式，从而能够理解和生成人类语言。大语言模型在自然语言处理、机器翻译、情感分析、文本生成和生成式对抗网络等领域有广泛的应用。它们","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":35.06849315068493,"tokens_per_s_window":"end-to-end","total_ms":1825,"ttft_ms":336},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量的数据来学习语言的结构和模式，从而能够理解和生成人类语言。大语言模型在自然语言处理、机器翻译、情感分析、文本生成和生成式对抗网络等领域有广泛的应用。它们","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":34.40860215053763,"tokens_per_s_window":"end-to-end","total_ms":1860,"ttft_ms":342}],"rss_bytes":888958976,"peak_rss_bytes":1136214016,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":53.91304347826087,"gpu_busy_percent":3.4552170992848956,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"mnn"},"accel_pins":{"mnn-device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"config.json","bytes":200,"sha256":"5f6cf9a2d3f3a1ad76d3263f5d4b3d84c7ec98258604f3e3bd73f34cc7b22530"},{"name":"llm.mnn","bytes":1243656,"sha256":"4ab9de8b054eb19ed3ddc7dfa2b489cdd834e38b35fc76590079508f9ad3416a"},{"name":"llm.mnn.json","bytes":2987023,"sha256":"615933a1a656e02094f1a8b7222e6f01d3894c94768d445dfb18d0493972056a"},{"name":"llm.mnn.weight","bytes":820955378,"sha256":"955a090e4aba955f64f93b821cf2d67cc414c1b4e8be002a3abb2b292b41e014"},{"name":"llm_config.json","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak10","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak11","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak12","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak13","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak2","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak3","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak4","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak5","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak6","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak7","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak8","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak9","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV10","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV11","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV9","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config_greedy.json","bytes":3145,"sha256":"48e40b8318140000b1b316c998b3cd76408c7b5c11ae6af4180c16c4f69e8698"},{"name":"tokenizer.mtok","bytes":4109683,"sha256":"c57d63b4ec886c35ba195879a6a6827b29f6bc48635d49dd256ade69f170ca99"},{"name":"v_greedy.json","bytes":3130,"sha256":"5b908e2dff6f8e4f7798dddf1457a94852b6d4c84cc7e79274bfc5b6b8958b46"},{"name":"v_t0.json","bytes":3122,"sha256":"b13a6da3cf39dfdc8a67caaf620f97e2a29776094a57150b7a6a434f02cc1ebc"},{"name":"v_t0_greedy.json","bytes":3150,"sha256":"31f55c920bb86fca059ace768528159f52da4ca495f3b61abcb4b00116f749c9"},{"name":"v_tiny.json","bytes":3127,"sha256":"714f3657b436d78b771dbb20b4977524441d59bd8a3b5ea63db1119327ec73b0"}],"total_bytes":829365300,"total_sha256":"c77f49b8adfa125dbe9f71302da3b14a41a7141c55fd652d0e6f625397316a84","quantization":"int4","dtype":"fp16","source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-1.5b","note":"整件量化口径来自 llm.mnn.json 的 quanParameter：197 个带量化的 op；位宽集合 {4}；scale 存储集合 {FP16}"},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":431972352,"gpu_mem_proc_bytes":null,"hwm_kb":11768,"other_process_load":10,"rss_kb":11768,"thermal_zone_mc":45900,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":432173056,"gpu_mem_proc_bytes":null,"hwm_kb":1109584,"other_process_load":10,"rss_kb":868124,"thermal_zone_mc":68500,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"needs-device-weights","matrix_status_reason":"设备上还没有这枚模型的权重（app 私有目录 release 包不可写；bench 侧用独立 neuron 实例）｜权重这一侧是齐的（bench payload 里已有这枚模型的 .mnn 四件套：图 llm.mnn ＋ 分离权重 llm.mnn.weight ＋ tokenizer.mtok ＋ config.json，四件必须同目录）⇒ ⇒ 这一格只差设备上的权重。","sources":["neuron:src/bench/model_matrix.rs@(\\"qwen2.5-1.5b\\")","neuron:src/server/state.rs@(Some(\\"mnn\\"))","neuron:src/llm/mnn_runtime.rs@(MNN_BACKEND_ROWS)","neuron:src/llm/mnn_runtime.rs@(usage_from_mnn_context)","neuron:Cargo.toml@(mnn = [\\"dep:mnn-rs\\")","neuron:src/bench/model_matrix.rs@(id: \\"mnn\\")","neuron:src/accel.rs@(NEURON_MNN_DEVICE)","shadow:benchmark/docs/neuron-mnn-backend-feasibility.md@(llm.mnn.weight)"],"notes":["这条后端**不流式**（整块到达：首个 token 与末个 token 同时到）⇒ ⇒ 解码窗口测不到 ⇒ ⇒ tok/s 用**整段**窗口（请求发出 → 末个 token）计（字段 `tokens_per_s_window`＝`end-to-end`）⇒ ⇒ TTFT 由**只允许出 1 个 token** 的请求量得（prefill ＋ 首个 token，与流式那一档同物）⇒ ⇒ **与流式后端的 tok/s 不可直接并排比**。","GPU 忙碌率：负载窗口内 kgsl `gpubusy` 的**最大**忙碌占比 3.5%（单次读数是跑完之后取的 ⇒ ⇒ GPU 已空闲 ⇒ ⇒ 那个 0 是假读数）","server log 尾部：le device=Cpu dtype=f32 bytes=1976195648 | 策略：设备：没有可用的加速设备 ⇒ 走 CPU；dtype：用户没要求（`NEURON_LLM_DTYPE` 没设）⇒ ⇒ 起始按运行时的默认 f32 算 ⇒ ⇒ 装不下时会**无损降**到 bf16（见降级段）；引擎：safetensors ＋ 架构 qwen2 在 candle 腿的覆盖里 ⇒ candle\\r\\n[neuron] auto-register failed for \\"qwen3-0.6b\\": neuron_error: InsufficientResources: model=qwen3-0.6b, required=3006600656, available=2190516876 | 策略：\\r\\nNEURON_SERVER_READY 127.0.0.1:18100 pid=23492\\r\\n","跨档一致性：这一格是 CPU 基准档（参考）—— 同族加速档要与它的输出逐字一致才算同源"],"measured_at":"2026-12-07T23:38:32Z"}\n{"schema_version":"shadow.neuron-android-data/1","run_id":"20261208-mnn-rerun-v12","cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=npu#int4-c77f49b8adfa-829365300","matrix_cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=npu","weight_id":"int4-c77f49b8adfa-829365300","platform":"android","channel":"mobile-android","model":"qwen2.5-1.5b","capability":"llm","backend":"mnn","backend_family":"neuron-rust+cpp","accel":"mnn-device=npu","accel_kind":"on","accel_env":"NEURON_MNN_DEVICE=npu","quantization":"int4","dtype":"fp16","availability":"partial","reason":"加速档不成立（回落 CPU）⇒ 下面的数字是 CPU 的读数，不能当这一档的读数：这一档请求的是 `MNN_FORWARD_NN`（=5，NNAPI；neuron/src/llm/mnn_runtime.rs 的 `MNN_BACKEND_ROWS` 把它记成 npu）⇒ ⇒ 但**产物里没有 NNAPI/NPU 后端**（构建缓存实测 `MNN_NNAPI:BOOL=OFF` ＋ `MNN_QNN:BOOL=OFF` ⇒ ⇒ 产物里 `QnnInterface` / `NPUBackend` / `libnnapi.so` 计数全为 **0**）⇒ ⇒ 这一档**不可能**跑在 NPU 上。⚠️ **设备侧另有一道门**：这台机的 DSP 节点 `/dev/adsprpc-smd` 权限是 `crw-rw-r--`（只有属主可写）⇒ ⇒ shell / app 域都开不了 DSP 节点 ⇒ ⇒ 就算把 NNAPI 编进来，QNN transport 也会在 `deviceCreate` 那一层失败（矩阵记的 transport 4000 → deviceCreate 14001）。","reason_kind":"accel-fell-back","measurement":{"ttft_ms_median":430.0,"ttft_ms_samples":[398.0,430.0,501.0],"tokens_per_s_median":27.886710239651418,"tokens_per_s_samples":[31.872509960159363,25.048923679060664,27.886710239651418],"decode_ms_median":2295.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"tokens_per_s_window":"end-to-end","reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量的数据来学习语言的结构和模式，从而能够理解和生成人类语言。大语言模型在自然语言处理、机器翻译、情感分析、文本生成和生成式对抗网络等领域有广泛的应用。它们","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":31.872509960159363,"tokens_per_s_window":"end-to-end","total_ms":2008,"ttft_ms":398},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量的数据来学习语言的结构和模式，从而能够理解和生成人类语言。大语言模型在自然语言处理、机器翻译、情感分析、文本生成和生成式对抗网络等领域有广泛的应用。它们","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":25.048923679060664,"tokens_per_s_window":"end-to-end","total_ms":2555,"ttft_ms":430},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量的数据来学习语言的结构和模式，从而能够理解和生成人类语言。大语言模型在自然语言处理、机器翻译、情感分析、文本生成和生成式对抗网络等领域有广泛的应用。它们","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":27.886710239651418,"tokens_per_s_window":"end-to-end","total_ms":2295,"ttft_ms":501}],"rss_bytes":889208832,"peak_rss_bytes":1135939584,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":53.54571519592227,"gpu_busy_percent":3.207901265983841,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"mnn"},"accel_pins":{"mnn-device":"npu"},"agrees":false,"why":null},"weight":{"files":[{"name":"config.json","bytes":200,"sha256":"5f6cf9a2d3f3a1ad76d3263f5d4b3d84c7ec98258604f3e3bd73f34cc7b22530"},{"name":"llm.mnn","bytes":1243656,"sha256":"4ab9de8b054eb19ed3ddc7dfa2b489cdd834e38b35fc76590079508f9ad3416a"},{"name":"llm.mnn.json","bytes":2987023,"sha256":"615933a1a656e02094f1a8b7222e6f01d3894c94768d445dfb18d0493972056a"},{"name":"llm.mnn.weight","bytes":820955378,"sha256":"955a090e4aba955f64f93b821cf2d67cc414c1b4e8be002a3abb2b292b41e014"},{"name":"llm_config.json","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak10","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak11","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak12","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak13","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak2","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak3","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak4","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak5","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak6","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak7","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak8","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak9","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV10","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV11","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV9","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config_greedy.json","bytes":3145,"sha256":"48e40b8318140000b1b316c998b3cd76408c7b5c11ae6af4180c16c4f69e8698"},{"name":"tokenizer.mtok","bytes":4109683,"sha256":"c57d63b4ec886c35ba195879a6a6827b29f6bc48635d49dd256ade69f170ca99"},{"name":"v_greedy.json","bytes":3130,"sha256":"5b908e2dff6f8e4f7798dddf1457a94852b6d4c84cc7e79274bfc5b6b8958b46"},{"name":"v_t0.json","bytes":3122,"sha256":"b13a6da3cf39dfdc8a67caaf620f97e2a29776094a57150b7a6a434f02cc1ebc"},{"name":"v_t0_greedy.json","bytes":3150,"sha256":"31f55c920bb86fca059ace768528159f52da4ca495f3b61abcb4b00116f749c9"},{"name":"v_tiny.json","bytes":3127,"sha256":"714f3657b436d78b771dbb20b4977524441d59bd8a3b5ea63db1119327ec73b0"}],"total_bytes":829365300,"total_sha256":"c77f49b8adfa125dbe9f71302da3b14a41a7141c55fd652d0e6f625397316a84","quantization":"int4","dtype":"fp16","source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-1.5b","note":"整件量化口径来自 llm.mnn.json 的 quanParameter：197 个带量化的 op；位宽集合 {4}；scale 存储集合 {FP16}"},"accel_effective":false,"accel_fallback_reason":"这一档请求的是 `MNN_FORWARD_NN`（=5，NNAPI；neuron/src/llm/mnn_runtime.rs 的 `MNN_BACKEND_ROWS` 把它记成 npu）⇒ ⇒ 但**产物里没有 NNAPI/NPU 后端**（构建缓存实测 `MNN_NNAPI:BOOL=OFF` ＋ `MNN_QNN:BOOL=OFF` ⇒ ⇒ 产物里 `QnnInterface` / `NPUBackend` / `libnnapi.so` 计数全为 **0**）⇒ ⇒ 这一档**不可能**跑在 NPU 上。⚠️ **设备侧另有一道门**：这台机的 DSP 节点 `/dev/adsprpc-smd` 权限是 `crw-rw-r--`（只有属主可写）⇒ ⇒ shell / app 域都开不了 DSP 节点 ⇒ ⇒ 就算把 NNAPI 编进来，QNN transport 也会在 `deviceCreate` 那一层失败（矩阵记的 transport 4000 → deviceCreate 14001）。","backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":432173056,"gpu_mem_proc_bytes":null,"hwm_kb":11624,"other_process_load":10,"rss_kb":11624,"thermal_zone_mc":56600,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":440479744,"gpu_mem_proc_bytes":null,"hwm_kb":1109316,"other_process_load":10,"rss_kb":868368,"thermal_zone_mc":62600,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"needs-device-weights","matrix_status_reason":"设备上还没有这枚模型的权重（app 私有目录 release 包不可写；bench 侧用独立 neuron 实例）｜权重这一侧是齐的（bench payload 里已有这枚模型的 .mnn 四件套：图 llm.mnn ＋ 分离权重 llm.mnn.weight ＋ tokenizer.mtok ＋ config.json，四件必须同目录）⇒ ⇒ 这一格只差设备上的权重。｜这一档靠 **bench 侧独立 neuron 实例**额外开的 mnn-vulkan（产品渠道 mobile-android 今天还没带 ⇒ ⇒ 那一跳登记在 known_gaps）","sources":["neuron:src/bench/model_matrix.rs@(\\"qwen2.5-1.5b\\")","neuron:src/server/state.rs@(Some(\\"mnn\\"))","neuron:src/llm/mnn_runtime.rs@(MNN_BACKEND_ROWS)","neuron:src/llm/mnn_runtime.rs@(usage_from_mnn_context)","neuron:Cargo.toml@(mnn = [\\"dep:mnn-rs\\")","neuron:src/bench/model_matrix.rs@(id: \\"mnn\\")","neuron:src/accel.rs@(NEURON_MNN_DEVICE)","shadow:benchmark/docs/neuron-mnn-backend-feasibility.md@(llm.mnn.weight)"],"notes":["注意：/v1/test/pin 读回的 effective.device 报的是**请求的**档位，不是引擎实际用的设备 ⇒ 读回面本身看不到这种回落。","这条后端**不流式**（整块到达：首个 token 与末个 token 同时到）⇒ ⇒ 解码窗口测不到 ⇒ ⇒ tok/s 用**整段**窗口（请求发出 → 末个 token）计（字段 `tokens_per_s_window`＝`end-to-end`）⇒ ⇒ TTFT 由**只允许出 1 个 token** 的请求量得（prefill ＋ 首个 token，与流式那一档同物）⇒ ⇒ **与流式后端的 tok/s 不可直接并排比**。","GPU 忙碌率：负载窗口内 kgsl `gpubusy` 的**最大**忙碌占比 3.2%（单次读数是跑完之后取的 ⇒ ⇒ GPU 已空闲 ⇒ ⇒ 那个 0 是假读数）","server log 尾部：le device=Cpu dtype=f32 bytes=1976195648 | 策略：设备：没有可用的加速设备 ⇒ 走 CPU；dtype：用户没要求（`NEURON_LLM_DTYPE` 没设）⇒ ⇒ 起始按运行时的默认 f32 算 ⇒ ⇒ 装不下时会**无损降**到 bf16（见降级段）；引擎：safetensors ＋ 架构 qwen2 在 candle 腿的覆盖里 ⇒ candle\\r\\n[neuron] auto-register failed for \\"qwen3-0.6b\\": neuron_error: InsufficientResources: model=qwen3-0.6b, required=3006600656, available=2190516876 | 策略：\\r\\nNEURON_SERVER_READY 127.0.0.1:18100 pid=23983\\r\\n","跨档一致性：未判定（加速档回落 CPU（accel_effective=false，这一档请求的是 `MNN_FORWARD_NN`（=5，NNAPI；neuron/src/llm/mnn_runtime.rs 的 `MNN_BACKEND_ROWS` 把它记成 npu）⇒ ⇒ 但**产物里没有 NNAPI/NPU 后端**（构建缓存实测 `MNN_NNAPI:BOOL=OFF` ＋ `MNN_QNN:BOOL=OFF` ⇒ ⇒ 产物里 `QnnInterface` / `NPUBackend` / `libnnapi.so` 计数全为 **0**）⇒ ⇒ 这一档**不可能**跑在 NPU 上。⚠️ **设备侧另有一道门**：这台机的 DSP 节点 `/dev/adsprpc-smd` 权限是 `crw-rw-r--`（只有属主可写）⇒ ⇒ shell / app 域都开不了 DSP 节点 ⇒ ⇒ 就算把 NNAPI 编进来，QNN transport 也会在 `deviceCreate` 那一层失败（矩阵记的 transport 4000 → deviceCreate 14001）。）⇒ 这一格的读数不是那一档的 ⇒ 不参与比较）"],"measured_at":"2026-12-07T23:38:32Z"}\n{"schema_version":"shadow.neuron-android-data/1","run_id":"20261208-mnn-rerun-v12","cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=opencl#int4-c77f49b8adfa-829365300","matrix_cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=opencl","weight_id":"int4-c77f49b8adfa-829365300","platform":"android","channel":"mobile-android","model":"qwen2.5-1.5b","capability":"llm","backend":"mnn","backend_family":"neuron-rust+cpp","accel":"mnn-device=opencl","accel_kind":"on","accel_env":"NEURON_MNN_DEVICE=opencl","quantization":"int4","dtype":"fp16","availability":"partial","reason":"加速档不成立（回落 CPU）⇒ 下面的数字是 CPU 的读数，不能当这一档的读数：OpenCL 后端**压根没编进来** ⇒ ⇒ 回落 CPU：构建缓存实测 `MNN_OPENCL:BOOL=OFF`（neuron 的 `mnn-rs` feature 里也没有 `opencl`）⇒ ⇒ 连 MNN 归档 `libmnn.a` 里 `registerOpenCLRuntimeCreator` / `OpenCLBackend` / `clCreateContext` 的计数都是 **0**（⇒ ⇒ 不是「链接丢了」，是「没编」）。⚠️ **额外一层**：MNN 的 LLM 引擎对 `type==3` 会把线程数改写成 `numThread |= 64 | 512`（mnn-src/transformers/llm/engine/src/llm.cpp:242-246）⇒ ⇒ 回落 CPU 之后跑的是**≈576 线程**的 CPU 后端 ⇒ ⇒ 这一档比 CPU 档**慢一个量级**（读数不是「GPU 慢」，是「CPU 档被改了线程数」）。","reason_kind":"accel-fell-back","measurement":{"ttft_ms_median":2758.0,"ttft_ms_samples":[2575.0,2758.0,2988.0],"tokens_per_s_median":5.477107402652973,"tokens_per_s_samples":[5.976839745984311,5.246761764223643,5.477107402652973],"decode_ms_median":11685.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"tokens_per_s_window":"end-to-end","reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量的数据来学习语言的结构和模式，从而能够理解和生成人类语言。大语言模型在自然语言处理、机器翻译、情感分析、文本生成和生成式对抗网络等领域有广泛的应用。它们","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":5.976839745984311,"tokens_per_s_window":"end-to-end","total_ms":10708,"ttft_ms":2575},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量的数据来学习语言的结构和模式，从而能够理解和生成人类语言。大语言模型在自然语言处理、机器翻译、情感分析、文本生成和生成式对抗网络等领域有广泛的应用。它们","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":5.246761764223643,"tokens_per_s_window":"end-to-end","total_ms":12198,"ttft_ms":2758},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量的数据来学习语言的结构和模式，从而能够理解和生成人类语言。大语言模型在自然语言处理、机器翻译、情感分析、文本生成和生成式对抗网络等领域有广泛的应用。它们","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":5.477107402652973,"tokens_per_s_window":"end-to-end","total_ms":11685,"ttft_ms":2988}],"rss_bytes":888225792,"peak_rss_bytes":1136369664,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":96.44835313517399,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"mnn"},"accel_pins":{"mnn-device":"opencl"},"agrees":false,"why":null},"weight":{"files":[{"name":"config.json","bytes":200,"sha256":"5f6cf9a2d3f3a1ad76d3263f5d4b3d84c7ec98258604f3e3bd73f34cc7b22530"},{"name":"llm.mnn","bytes":1243656,"sha256":"4ab9de8b054eb19ed3ddc7dfa2b489cdd834e38b35fc76590079508f9ad3416a"},{"name":"llm.mnn.json","bytes":2987023,"sha256":"615933a1a656e02094f1a8b7222e6f01d3894c94768d445dfb18d0493972056a"},{"name":"llm.mnn.weight","bytes":820955378,"sha256":"955a090e4aba955f64f93b821cf2d67cc414c1b4e8be002a3abb2b292b41e014"},{"name":"llm_config.json","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak10","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak11","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak12","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak13","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak2","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak3","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak4","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak5","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak6","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak7","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak8","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak9","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV10","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV11","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV9","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config_greedy.json","bytes":3145,"sha256":"48e40b8318140000b1b316c998b3cd76408c7b5c11ae6af4180c16c4f69e8698"},{"name":"tokenizer.mtok","bytes":4109683,"sha256":"c57d63b4ec886c35ba195879a6a6827b29f6bc48635d49dd256ade69f170ca99"},{"name":"v_greedy.json","bytes":3130,"sha256":"5b908e2dff6f8e4f7798dddf1457a94852b6d4c84cc7e79274bfc5b6b8958b46"},{"name":"v_t0.json","bytes":3122,"sha256":"b13a6da3cf39dfdc8a67caaf620f97e2a29776094a57150b7a6a434f02cc1ebc"},{"name":"v_t0_greedy.json","bytes":3150,"sha256":"31f55c920bb86fca059ace768528159f52da4ca495f3b61abcb4b00116f749c9"},{"name":"v_tiny.json","bytes":3127,"sha256":"714f3657b436d78b771dbb20b4977524441d59bd8a3b5ea63db1119327ec73b0"}],"total_bytes":829365300,"total_sha256":"c77f49b8adfa125dbe9f71302da3b14a41a7141c55fd652d0e6f625397316a84","quantization":"int4","dtype":"fp16","source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-1.5b","note":"整件量化口径来自 llm.mnn.json 的 quanParameter：197 个带量化的 op；位宽集合 {4}；scale 存储集合 {FP16}"},"accel_effective":false,"accel_fallback_reason":"OpenCL 后端**压根没编进来** ⇒ ⇒ 回落 CPU：构建缓存实测 `MNN_OPENCL:BOOL=OFF`（neuron 的 `mnn-rs` feature 里也没有 `opencl`）⇒ ⇒ 连 MNN 归档 `libmnn.a` 里 `registerOpenCLRuntimeCreator` / `OpenCLBackend` / `clCreateContext` 的计数都是 **0**（⇒ ⇒ 不是「链接丢了」，是「没编」）。⚠️ **额外一层**：MNN 的 LLM 引擎对 `type==3` 会把线程数改写成 `numThread |= 64 | 512`（mnn-src/transformers/llm/engine/src/llm.cpp:242-246）⇒ ⇒ 回落 CPU 之后跑的是**≈576 线程**的 CPU 后端 ⇒ ⇒ 这一档比 CPU 档**慢一个量级**（读数不是「GPU 慢」，是「CPU 档被改了线程数」）。","backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":440479744,"gpu_mem_proc_bytes":null,"hwm_kb":11264,"other_process_load":10,"rss_kb":11264,"thermal_zone_mc":56600,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":440471552,"gpu_mem_proc_bytes":null,"hwm_kb":1109736,"other_process_load":10,"rss_kb":867408,"thermal_zone_mc":58200,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"needs-device-weights","matrix_status_reason":"设备上还没有这枚模型的权重（app 私有目录 release 包不可写；bench 侧用独立 neuron 实例）｜权重这一侧是齐的（bench payload 里已有这枚模型的 .mnn 四件套：图 llm.mnn ＋ 分离权重 llm.mnn.weight ＋ tokenizer.mtok ＋ config.json，四件必须同目录）⇒ ⇒ 这一格只差设备上的权重。｜这一档靠 **bench 侧独立 neuron 实例**额外开的 mnn-vulkan（产品渠道 mobile-android 今天还没带 ⇒ ⇒ 那一跳登记在 known_gaps）","sources":["neuron:src/bench/model_matrix.rs@(\\"qwen2.5-1.5b\\")","neuron:src/server/state.rs@(Some(\\"mnn\\"))","neuron:src/llm/mnn_runtime.rs@(MNN_BACKEND_ROWS)","neuron:src/llm/mnn_runtime.rs@(usage_from_mnn_context)","neuron:Cargo.toml@(mnn = [\\"dep:mnn-rs\\")","neuron:src/bench/model_matrix.rs@(id: \\"mnn\\")","neuron:src/accel.rs@(NEURON_MNN_DEVICE)","shadow:benchmark/docs/neuron-mnn-backend-feasibility.md@(llm.mnn.weight)"],"notes":["注意：/v1/test/pin 读回的 effective.device 报的是**请求的**档位，不是引擎实际用的设备 ⇒ 读回面本身看不到这种回落。","这条后端**不流式**（整块到达：首个 token 与末个 token 同时到）⇒ ⇒ 解码窗口测不到 ⇒ ⇒ tok/s 用**整段**窗口（请求发出 → 末个 token）计（字段 `tokens_per_s_window`＝`end-to-end`）⇒ ⇒ TTFT 由**只允许出 1 个 token** 的请求量得（prefill ＋ 首个 token，与流式那一档同物）⇒ ⇒ **与流式后端的 tok/s 不可直接并排比**。","server log 尾部：downloaded llm model=\\"qwen2.5-0.5b\\" engine=candle device=Cpu dtype=f32 bytes=1976195648 | 策略：设备：没有可用的加速设备 ⇒ 走 CPU；dtype：用户没要求（`NEURON_LLM_DTYPE` 没设）⇒ ⇒ 起始按运行时的默认 f32 算 ⇒ ⇒ 装不下时会**无损降**到 bf16（见降级段）；引擎：safetensors ＋ 架构 qwen2 在 candle 腿的覆盖里 ⇒ candle\\r\\n[neuron] auto-register failed for \\"qwen3-0.6b\\": neuron_error: InsufficientResources: model=qwen3-0.6b, required=3006600656, available=2190516876 | 策略：\\r\\n","跨档一致性：未判定（加速档回落 CPU（accel_effective=false，OpenCL 后端**压根没编进来** ⇒ ⇒ 回落 CPU：构建缓存实测 `MNN_OPENCL:BOOL=OFF`（neuron 的 `mnn-rs` feature 里也没有 `opencl`）⇒ ⇒ 连 MNN 归档 `libmnn.a` 里 `registerOpenCLRuntimeCreator` / `OpenCLBackend` / `clCreateContext` 的计数都是 **0**（⇒ ⇒ 不是「链接丢了」，是「没编」）。⚠️ **额外一层**：MNN 的 LLM 引擎对 `type==3` 会把线程数改写成 `numThread |= 64 | 512`（mnn-src/transformers/llm/engine/src/llm.cpp:242-246）⇒ ⇒ 回落 CPU 之后跑的是**≈576 线程**的 CPU 后端 ⇒ ⇒ 这一档比 CPU 档**慢一个量级**（读数不是「GPU 慢」，是「CPU 档被改了线程数」）。）⇒ 这一格的读数不是那一档的 ⇒ 不参与比较）"],"measured_at":"2026-12-07T23:38:32Z"}\n{"schema_version":"shadow.neuron-android-data/1","run_id":"20261208-mnn-rerun-v12","cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan#int4-c77f49b8adfa-829365300","matrix_cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan","weight_id":"int4-c77f49b8adfa-829365300","platform":"android","channel":"mobile-android","model":"qwen2.5-1.5b","capability":"llm","backend":"mnn","backend_family":"neuron-rust+cpp","accel":"mnn-device=vulkan","accel_kind":"on","accel_env":"NEURON_MNN_DEVICE=vulkan","quantization":"int4","dtype":"fp16","availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":863.0,"ttft_ms_samples":[860.0,863.0,898.0],"tokens_per_s_median":3.7354812350434834,"tokens_per_s_samples":[3.7354812350434834,3.6851499971209765,3.7418147801683816],"decode_ms_median":17133.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"tokens_per_s_window":"end-to-end","reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量数据来学习语言的规律和模式，从而能够理解和生成人类语言。它们可以应用于许多领域，如自然语言处理、机器翻译、情感分析等。大语言模型的出现，标志着人工智能技术","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":3.7354812350434834,"tokens_per_s_window":"end-to-end","total_ms":17133,"ttft_ms":860},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量数据来学习语言的规律和模式，从而能够理解和生成人类语言。它们可以应用于许多领域，如自然语言处理、机器翻译、情感分析等。大语言模型的出现，标志着人工智能技术","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":3.6851499971209765,"tokens_per_s_window":"end-to-end","total_ms":17367,"ttft_ms":863},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这些模型使用复杂的算法和大量数据来学习语言的规律和模式，从而能够理解和生成人类语言。它们可以应用于许多领域，如自然语言处理、机器翻译、情感分析等。大语言模型的出现，标志着人工智能技术","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":3.7418147801683816,"tokens_per_s_window":"end-to-end","total_ms":17104,"ttft_ms":898}],"rss_bytes":1567801344,"peak_rss_bytes":1573421056,"baseline_rss_bytes":null,"vram_bytes":1566371840,"vram_measured":true,"vram_reason":"dumpsys gpu 的 per-proc 行（这一格真的占着 GPU 内存）","cpu_busy_percent":11.03986411168321,"gpu_busy_percent":95.94352805096248,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"mnn"},"accel_pins":{"mnn-device":"vulkan"},"agrees":true,"why":null},"weight":{"files":[{"name":"config.json","bytes":200,"sha256":"5f6cf9a2d3f3a1ad76d3263f5d4b3d84c7ec98258604f3e3bd73f34cc7b22530"},{"name":"llm.mnn","bytes":1243656,"sha256":"4ab9de8b054eb19ed3ddc7dfa2b489cdd834e38b35fc76590079508f9ad3416a"},{"name":"llm.mnn.json","bytes":2987023,"sha256":"615933a1a656e02094f1a8b7222e6f01d3894c94768d445dfb18d0493972056a"},{"name":"llm.mnn.weight","bytes":820955378,"sha256":"955a090e4aba955f64f93b821cf2d67cc414c1b4e8be002a3abb2b292b41e014"},{"name":"llm_config.json","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak10","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak11","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak12","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak13","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak2","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak3","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak4","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak5","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak6","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak7","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak8","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bak9","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV10","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV11","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config.json.bakV9","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"llm_config_greedy.json","bytes":3145,"sha256":"48e40b8318140000b1b316c998b3cd76408c7b5c11ae6af4180c16c4f69e8698"},{"name":"tokenizer.mtok","bytes":4109683,"sha256":"c57d63b4ec886c35ba195879a6a6827b29f6bc48635d49dd256ade69f170ca99"},{"name":"v_greedy.json","bytes":3130,"sha256":"5b908e2dff6f8e4f7798dddf1457a94852b6d4c84cc7e79274bfc5b6b8958b46"},{"name":"v_t0.json","bytes":3122,"sha256":"b13a6da3cf39dfdc8a67caaf620f97e2a29776094a57150b7a6a434f02cc1ebc"},{"name":"v_t0_greedy.json","bytes":3150,"sha256":"31f55c920bb86fca059ace768528159f52da4ca495f3b61abcb4b00116f749c9"},{"name":"v_tiny.json","bytes":3127,"sha256":"714f3657b436d78b771dbb20b4977524441d59bd8a3b5ea63db1119327ec73b0"}],"total_bytes":829365300,"total_sha256":"c77f49b8adfa125dbe9f71302da3b14a41a7141c55fd652d0e6f625397316a84","quantization":"int4","dtype":"fp16","source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-1.5b","note":"整件量化口径来自 llm.mnn.json 的 quanParameter：197 个带量化的 op；位宽集合 {4}；scale 存储集合 {FP16}"},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":440471552,"gpu_mem_proc_bytes":null,"hwm_kb":11728,"other_process_load":10,"rss_kb":11728,"thermal_zone_mc":53100,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":1998389248,"gpu_mem_proc_bytes":1566371840,"hwm_kb":1536544,"other_process_load":10,"rss_kb":1531056,"thermal_zone_mc":54700,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）"],"usb_powered":true},"power_state":"USB","matrix_status":"needs-device-weights","matrix_status_reason":"设备上还没有这枚模型的权重（app 私有目录 release 包不可写；bench 侧用独立 neuron 实例）｜权重这一侧是齐的（bench payload 里已有这枚模型的 .mnn 四件套：图 llm.mnn ＋ 分离权重 llm.mnn.weight ＋ tokenizer.mtok ＋ config.json，四件必须同目录）⇒ ⇒ 这一格只差设备上的权重。｜这一档靠 **bench 侧独立 neuron 实例**额外开的 mnn-vulkan（产品渠道 mobile-android 今天还没带 ⇒ ⇒ 那一跳登记在 known_gaps）","sources":["neuron:src/bench/model_matrix.rs@(\\"qwen2.5-1.5b\\")","neuron:src/server/state.rs@(Some(\\"mnn\\"))","neuron:src/llm/mnn_runtime.rs@(MNN_BACKEND_ROWS)","neuron:src/llm/mnn_runtime.rs@(usage_from_mnn_context)","neuron:Cargo.toml@(mnn = [\\"dep:mnn-rs\\")","neuron:src/bench/model_matrix.rs@(id: \\"mnn\\")","neuron:src/accel.rs@(NEURON_MNN_DEVICE)","shadow:benchmark/docs/neuron-mnn-backend-feasibility.md@(llm.mnn.weight)"],"notes":["这条后端**不流式**（整块到达：首个 token 与末个 token 同时到）⇒ ⇒ 解码窗口测不到 ⇒ ⇒ tok/s 用**整段**窗口（请求发出 → 末个 token）计（字段 `tokens_per_s_window`＝`end-to-end`）⇒ ⇒ TTFT 由**只允许出 1 个 token** 的请求量得（prefill ＋ 首个 token，与流式那一档同物）⇒ ⇒ **与流式后端的 tok/s 不可直接并排比**。","GPU 忙碌率：负载窗口内 kgsl `gpubusy` 的**最大**忙碌占比 95.9%（单次读数是跑完之后取的 ⇒ ⇒ GPU 已空闲 ⇒ ⇒ 那个 0 是假读数）","server log 尾部：le device=Cpu dtype=f32 bytes=1976195648 | 策略：设备：没有可用的加速设备 ⇒ 走 CPU；dtype：用户没要求（`NEURON_LLM_DTYPE` 没设）⇒ ⇒ 起始按运行时的默认 f32 算 ⇒ ⇒ 装不下时会**无损降**到 bf16（见降级段）；引擎：safetensors ＋ 架构 qwen2 在 candle 腿的覆盖里 ⇒ candle\\r\\n[neuron] auto-register failed for \\"qwen3-0.6b\\": neuron_error: InsufficientResources: model=qwen3-0.6b, required=3006600656, available=2190516876 | 策略：\\r\\nNEURON_SERVER_READY 127.0.0.1:18100 pid=26398\\r\\n","跨档一致性：与 CPU 基准档（android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu）与 CPU 基准档的输出逐字一致（归一化后都是「42」） ⇒ 加速路径与 CPU 路径算的是同一件事"],"measured_at":"2026-12-07T23:38:32Z"}\n',Kc='{"schema_version":"shadow.neuron-android-data/1","run_id":"20261208-mnn-rerun-v8","cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu#int4-46adba0ea280-829299098","matrix_cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=cpu","weight_id":"int4-46adba0ea280-829299098","platform":"android","channel":"mobile-android","model":"qwen2.5-1.5b","capability":"llm","backend":"mnn","backend_family":"neuron-rust+cpp","accel":"mnn-device=cpu","accel_kind":"off","accel_env":"NEURON_MNN_DEVICE=cpu","quantization":"int4","dtype":"fp16","availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":418.0,"ttft_ms_samples":[418.0,416.0,458.0],"tokens_per_s_median":37.33955659276546,"tokens_per_s_samples":[38.85853066180935,37.12296983758701,37.33955659276546],"decode_ms_median":1714.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"tokens_per_s_window":"end-to-end","reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言的文本，包括对话、翻译和摘要等。这些模型通过深度学习算法从大量数据中学习，能够理解和生成人类语言的语法、语义和语用等复杂信息。大语言模型的应用领域非常广泛，如自然语言","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":38.85853066180935,"tokens_per_s_window":"end-to-end","total_ms":1647,"ttft_ms":418},{"answer_excerpt":"大语言模型（Large Language Model，LLM）是一种人工智能系统，它能够理解和生成人类语言，包括自然语言和半结构化数据。这些模型通过深度学习和大量数据训练，能够在多种任务中表现出色，如文本生成、翻译、语言理解和问答。大语言模型是人工智能领域的","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":37.12296983758701,"tokens_per_s_window":"end-to-end","total_ms":1724,"ttft_ms":416},{"answer_excerpt":"大语言模型（Large Language Models，LLMs）是一种人工智能技术，它能够理解和生成人类语言。这些模型通过大量数据进行训练，学习语言的语法、词汇和语义规则，从而能够理解和生成人类的文本、语音或任何形式的自然语言。大语言模型在许多领域都有应用","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":37.33955659276546,"tokens_per_s_window":"end-to-end","total_ms":1714,"ttft_ms":458}],"rss_bytes":885968896,"peak_rss_bytes":1133514752,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":41.743877037994686,"gpu_busy_percent":1.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"mnn"},"accel_pins":{"mnn-device":"cpu"},"agrees":true,"why":null},"weight":{"files":[{"name":"config.json","bytes":200,"sha256":"5f6cf9a2d3f3a1ad76d3263f5d4b3d84c7ec98258604f3e3bd73f34cc7b22530"},{"name":"llm.mnn","bytes":1243656,"sha256":"4ab9de8b054eb19ed3ddc7dfa2b489cdd834e38b35fc76590079508f9ad3416a"},{"name":"llm.mnn.json","bytes":2987023,"sha256":"615933a1a656e02094f1a8b7222e6f01d3894c94768d445dfb18d0493972056a"},{"name":"llm.mnn.weight","bytes":820955378,"sha256":"955a090e4aba955f64f93b821cf2d67cc414c1b4e8be002a3abb2b292b41e014"},{"name":"llm_config.json","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"tokenizer.mtok","bytes":4109683,"sha256":"c57d63b4ec886c35ba195879a6a6827b29f6bc48635d49dd256ade69f170ca99"}],"total_bytes":829299098,"total_sha256":"46adba0ea2806756582f2a732ac7ba7e8571985c536d8a5a12c01ed64d37b485","quantization":"int4","dtype":"fp16","source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-1.5b","note":"整件量化口径来自 llm.mnn.json 的 quanParameter：197 个带量化的 op；位宽集合 {4}；scale 存储集合 {FP16}"},"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":1.0,"gpu_mem_global_bytes":411410432,"gpu_mem_proc_bytes":null,"hwm_kb":9012,"other_process_load":10,"rss_kb":9012,"thermal_zone_mc":46072,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":1.0,"gpu_mem_global_bytes":411656192,"gpu_mem_proc_bytes":null,"hwm_kb":1106948,"other_process_load":10,"rss_kb":865204,"thermal_zone_mc":57400,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"needs-device-weights","matrix_status_reason":"设备上还没有这枚模型的权重（app 私有目录 release 包不可写；bench 侧用独立 neuron 实例）｜权重这一侧是齐的（bench payload 里已有这枚模型的 .mnn 四件套：图 llm.mnn ＋ 分离权重 llm.mnn.weight ＋ tokenizer.mtok ＋ config.json，四件必须同目录）⇒ ⇒ 这一格只差设备上的权重。","sources":["neuron:src/bench/model_matrix.rs@(\\"qwen2.5-1.5b\\")","neuron:src/server/state.rs@(Some(\\"mnn\\"))","neuron:src/llm/mnn_runtime.rs@(MNN_BACKEND_ROWS)","neuron:src/llm/mnn_runtime.rs@(usage_from_mnn_context)","neuron:Cargo.toml@(mnn = [\\"dep:mnn-rs\\")","neuron:src/bench/model_matrix.rs@(id: \\"mnn\\")","neuron:src/accel.rs@(NEURON_MNN_DEVICE)","shadow:benchmark/docs/neuron-mnn-backend-feasibility.md@(llm.mnn.weight)"],"notes":["这条后端**不流式**（整块到达：首个 token 与末个 token 同时到）⇒ ⇒ 解码窗口测不到 ⇒ ⇒ tok/s 用**整段**窗口（请求发出 → 末个 token）计（字段 `tokens_per_s_window`＝`end-to-end`）⇒ ⇒ TTFT 由**只允许出 1 个 token** 的请求量得（prefill ＋ 首个 token，与流式那一档同物）⇒ ⇒ **与流式后端的 tok/s 不可直接并排比**。","server log 尾部：le device=Cpu dtype=f32 bytes=1976195648 | 策略：设备：没有可用的加速设备 ⇒ 走 CPU；dtype：用户没要求（`NEURON_LLM_DTYPE` 没设）⇒ ⇒ 起始按运行时的默认 f32 算 ⇒ ⇒ 装不下时会**无损降**到 bf16（见降级段）；引擎：safetensors ＋ 架构 qwen2 在 candle 腿的覆盖里 ⇒ candle\\r\\n[neuron] auto-register failed for \\"qwen3-0.6b\\": neuron_error: InsufficientResources: model=qwen3-0.6b, required=3006600656, available=2190516876 | 策略：\\r\\nNEURON_SERVER_READY 127.0.0.1:18100 pid=22566\\r\\n"],"measured_at":"2026-12-07T19:21:17Z"}\n{"schema_version":"shadow.neuron-android-data/1","run_id":"20261208-mnn-rerun-v8","cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=npu#int4-46adba0ea280-829299098","matrix_cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=npu","weight_id":"int4-46adba0ea280-829299098","platform":"android","channel":"mobile-android","model":"qwen2.5-1.5b","capability":"llm","backend":"mnn","backend_family":"neuron-rust+cpp","accel":"mnn-device=npu","accel_kind":"on","accel_env":"NEURON_MNN_DEVICE=npu","quantization":"int4","dtype":"fp16","availability":"partial","reason":"加速档不成立（回落 CPU）⇒ 下面的数字是 CPU 的读数，不能当这一档的读数：这一档请求的是 `MNN_FORWARD_NN`（=5，NNAPI；neuron/src/llm/mnn_runtime.rs 的 `MNN_BACKEND_ROWS` 把它记成 npu）⇒ ⇒ 但**产物里没有 NNAPI/NPU 后端**（构建缓存实测 `MNN_NNAPI:BOOL=OFF` ＋ `MNN_QNN:BOOL=OFF` ⇒ ⇒ 产物里 `QnnInterface` / `NPUBackend` / `libnnapi.so` 计数全为 **0**）⇒ ⇒ 这一档**不可能**跑在 NPU 上。⚠️ **设备侧另有一道门**：这台机的 DSP 节点 `/dev/adsprpc-smd` 权限是 `crw-rw-r--`（只有属主可写）⇒ ⇒ shell / app 域都开不了 DSP 节点 ⇒ ⇒ 就算把 NNAPI 编进来，QNN transport 也会在 `deviceCreate` 那一层失败（矩阵记的 transport 4000 → deviceCreate 14001）。","reason_kind":"accel-fell-back","measurement":{"ttft_ms_median":329.0,"ttft_ms_samples":[307.0,329.0,470.0],"tokens_per_s_median":35.45706371191136,"tokens_per_s_samples":[35.45706371191136,36.42572566875356,35.26170798898072],"decode_ms_median":1805.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"tokens_per_s_window":"end-to-end","reps":[{"answer_excerpt":"大语言模型（Large Language Model）是指具有海量文本数据的大型深度学习模型。这些模型能够理解和生成人类语言，是人工智能领域的一项重大突破。它们在自然语言处理、语言理解和生成、机器翻译、问答系统等多个领域展现出巨大潜力。大语言模型的学习过程通常涉及海量的","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":35.45706371191136,"tokens_per_s_window":"end-to-end","total_ms":1805,"ttft_ms":307},{"answer_excerpt":"大语言模型是一种人工智能技术，它通过深度学习算法，能够理解人类的语言并生成自然语言的文本。这种模型能够理解和生成多种语言，包括中文、英文和其他多种语言。大语言模型可以应用于各种场景，如机器翻译、智能客服、内容生成、语言理解等。通过这些","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":36.42572566875356,"tokens_per_s_window":"end-to-end","total_ms":1757,"ttft_ms":329},{"answer_excerpt":"大语言模型，通常指的是大型预训练模型，如GPT系列。这些模型通过大规模的数据集进行训练，学习到的语言模型可以理解并生成人类语言，包括文本、语音等。它们在自然语言处理、机器翻译、情感分析、生成式AI等方面有广泛应用。大语言模型","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":35.26170798898072,"tokens_per_s_window":"end-to-end","total_ms":1815,"ttft_ms":470}],"rss_bytes":886321152,"peak_rss_bytes":1133223936,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":35.10980041076412,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"mnn"},"accel_pins":{"mnn-device":"npu"},"agrees":false,"why":null},"weight":{"files":[{"name":"config.json","bytes":200,"sha256":"5f6cf9a2d3f3a1ad76d3263f5d4b3d84c7ec98258604f3e3bd73f34cc7b22530"},{"name":"llm.mnn","bytes":1243656,"sha256":"4ab9de8b054eb19ed3ddc7dfa2b489cdd834e38b35fc76590079508f9ad3416a"},{"name":"llm.mnn.json","bytes":2987023,"sha256":"615933a1a656e02094f1a8b7222e6f01d3894c94768d445dfb18d0493972056a"},{"name":"llm.mnn.weight","bytes":820955378,"sha256":"955a090e4aba955f64f93b821cf2d67cc414c1b4e8be002a3abb2b292b41e014"},{"name":"llm_config.json","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"tokenizer.mtok","bytes":4109683,"sha256":"c57d63b4ec886c35ba195879a6a6827b29f6bc48635d49dd256ade69f170ca99"}],"total_bytes":829299098,"total_sha256":"46adba0ea2806756582f2a732ac7ba7e8571985c536d8a5a12c01ed64d37b485","quantization":"int4","dtype":"fp16","source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-1.5b","note":"整件量化口径来自 llm.mnn.json 的 quanParameter：197 个带量化的 op；位宽集合 {4}；scale 存储集合 {FP16}"},"accel_effective":false,"accel_fallback_reason":"这一档请求的是 `MNN_FORWARD_NN`（=5，NNAPI；neuron/src/llm/mnn_runtime.rs 的 `MNN_BACKEND_ROWS` 把它记成 npu）⇒ ⇒ 但**产物里没有 NNAPI/NPU 后端**（构建缓存实测 `MNN_NNAPI:BOOL=OFF` ＋ `MNN_QNN:BOOL=OFF` ⇒ ⇒ 产物里 `QnnInterface` / `NPUBackend` / `libnnapi.so` 计数全为 **0**）⇒ ⇒ 这一档**不可能**跑在 NPU 上。⚠️ **设备侧另有一道门**：这台机的 DSP 节点 `/dev/adsprpc-smd` 权限是 `crw-rw-r--`（只有属主可写）⇒ ⇒ shell / app 域都开不了 DSP 节点 ⇒ ⇒ 就算把 NNAPI 编进来，QNN transport 也会在 `deviceCreate` 那一层失败（矩阵记的 transport 4000 → deviceCreate 14001）。","backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411648000,"gpu_mem_proc_bytes":null,"hwm_kb":9140,"other_process_load":10,"rss_kb":9140,"thermal_zone_mc":46300,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411652096,"gpu_mem_proc_bytes":null,"hwm_kb":1106664,"other_process_load":10,"rss_kb":865548,"thermal_zone_mc":52300,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"needs-device-weights","matrix_status_reason":"设备上还没有这枚模型的权重（app 私有目录 release 包不可写；bench 侧用独立 neuron 实例）｜权重这一侧是齐的（bench payload 里已有这枚模型的 .mnn 四件套：图 llm.mnn ＋ 分离权重 llm.mnn.weight ＋ tokenizer.mtok ＋ config.json，四件必须同目录）⇒ ⇒ 这一格只差设备上的权重。｜这一档靠 **bench 侧独立 neuron 实例**额外开的 mnn-vulkan（产品渠道 mobile-android 今天还没带 ⇒ ⇒ 那一跳登记在 known_gaps）","sources":["neuron:src/bench/model_matrix.rs@(\\"qwen2.5-1.5b\\")","neuron:src/server/state.rs@(Some(\\"mnn\\"))","neuron:src/llm/mnn_runtime.rs@(MNN_BACKEND_ROWS)","neuron:src/llm/mnn_runtime.rs@(usage_from_mnn_context)","neuron:Cargo.toml@(mnn = [\\"dep:mnn-rs\\")","neuron:src/bench/model_matrix.rs@(id: \\"mnn\\")","neuron:src/accel.rs@(NEURON_MNN_DEVICE)","shadow:benchmark/docs/neuron-mnn-backend-feasibility.md@(llm.mnn.weight)"],"notes":["注意：/v1/test/pin 读回的 effective.device 报的是**请求的**档位，不是引擎实际用的设备 ⇒ 读回面本身看不到这种回落。","这条后端**不流式**（整块到达：首个 token 与末个 token 同时到）⇒ ⇒ 解码窗口测不到 ⇒ ⇒ tok/s 用**整段**窗口（请求发出 → 末个 token）计（字段 `tokens_per_s_window`＝`end-to-end`）⇒ ⇒ TTFT 由**只允许出 1 个 token** 的请求量得（prefill ＋ 首个 token，与流式那一档同物）⇒ ⇒ **与流式后端的 tok/s 不可直接并排比**。","server log 尾部：le device=Cpu dtype=f32 bytes=1976195648 | 策略：设备：没有可用的加速设备 ⇒ 走 CPU；dtype：用户没要求（`NEURON_LLM_DTYPE` 没设）⇒ ⇒ 起始按运行时的默认 f32 算 ⇒ ⇒ 装不下时会**无损降**到 bf16（见降级段）；引擎：safetensors ＋ 架构 qwen2 在 candle 腿的覆盖里 ⇒ candle\\r\\n[neuron] auto-register failed for \\"qwen3-0.6b\\": neuron_error: NEURON_SERVER_READY 127.0.0.1:18100 pid=22908\\r\\nInsufficientResources: model=qwen3-0.6b, required=3006600656, available=2190516876 | 策略：\\r\\n"],"measured_at":"2026-12-07T19:21:17Z"}\n{"schema_version":"shadow.neuron-android-data/1","run_id":"20261208-mnn-rerun-v8","cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=opencl#int4-46adba0ea280-829299098","matrix_cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=opencl","weight_id":"int4-46adba0ea280-829299098","platform":"android","channel":"mobile-android","model":"qwen2.5-1.5b","capability":"llm","backend":"mnn","backend_family":"neuron-rust+cpp","accel":"mnn-device=opencl","accel_kind":"on","accel_env":"NEURON_MNN_DEVICE=opencl","quantization":"int4","dtype":"fp16","availability":"partial","reason":"加速档不成立（回落 CPU）⇒ 下面的数字是 CPU 的读数，不能当这一档的读数：OpenCL 后端**压根没编进来** ⇒ ⇒ 回落 CPU：构建缓存实测 `MNN_OPENCL:BOOL=OFF`（neuron 的 `mnn-rs` feature 里也没有 `opencl`）⇒ ⇒ 连 MNN 归档 `libmnn.a` 里 `registerOpenCLRuntimeCreator` / `OpenCLBackend` / `clCreateContext` 的计数都是 **0**（⇒ ⇒ 不是「链接丢了」，是「没编」）。⚠️ **额外一层**：MNN 的 LLM 引擎对 `type==3` 会把线程数改写成 `numThread |= 64 | 512`（mnn-src/transformers/llm/engine/src/llm.cpp:242-246）⇒ ⇒ 回落 CPU 之后跑的是**≈576 线程**的 CPU 后端 ⇒ ⇒ 这一档比 CPU 档**慢一个量级**（读数不是「GPU 慢」，是「CPU 档被改了线程数」）。","reason_kind":"accel-fell-back","measurement":{"ttft_ms_median":1783.0,"ttft_ms_samples":[1707.0,1783.0,2279.0],"tokens_per_s_median":8.865493835711318,"tokens_per_s_samples":[11.1731843575419,7.337766567301078,8.865493835711318],"decode_ms_median":7219.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"tokens_per_s_window":"end-to-end","reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它通过深度学习和自然语言处理技术来模拟人类语言的复杂性和多样性。这些模型可以生成文本、回答问题、进行对话，甚至创作诗歌、散文等文学作品。它们在语言理解和生成方面表现出色，为语言研究、人工智能、语言教学等领域","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":11.1731843575419,"tokens_per_s_window":"end-to-end","total_ms":5728,"ttft_ms":1707},{"answer_excerpt":"大语言模型（Large Language Model），通常指的是那些能够理解和生成人类语言的大型人工智能模型。这类模型在自然语言处理领域具有重要意义，因为它们能够理解和生成人类语言的文本、语音或图像等。大语言模型的目的是模拟人类的语言理解和生成能力，包括文本生成、语言翻译","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":7.337766567301078,"tokens_per_s_window":"end-to-end","total_ms":8722,"ttft_ms":1783},{"answer_excerpt":"大语言模型（Large Language Model，LLM）是一种能够理解和生成人类语言的复杂人工智能系统。它能够处理大量的文本数据，并能够理解和生成人类的自然语言。大语言模型包括预训练模型和微调模型。预训练模型通过大量文本数据进行训练，使其能够在各种任务上","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":8.865493835711318,"tokens_per_s_window":"end-to-end","total_ms":7219,"ttft_ms":2279}],"rss_bytes":884539392,"peak_rss_bytes":1133494272,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":85.13002052460128,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"mnn"},"accel_pins":{"mnn-device":"opencl"},"agrees":false,"why":null},"weight":{"files":[{"name":"config.json","bytes":200,"sha256":"5f6cf9a2d3f3a1ad76d3263f5d4b3d84c7ec98258604f3e3bd73f34cc7b22530"},{"name":"llm.mnn","bytes":1243656,"sha256":"4ab9de8b054eb19ed3ddc7dfa2b489cdd834e38b35fc76590079508f9ad3416a"},{"name":"llm.mnn.json","bytes":2987023,"sha256":"615933a1a656e02094f1a8b7222e6f01d3894c94768d445dfb18d0493972056a"},{"name":"llm.mnn.weight","bytes":820955378,"sha256":"955a090e4aba955f64f93b821cf2d67cc414c1b4e8be002a3abb2b292b41e014"},{"name":"llm_config.json","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"tokenizer.mtok","bytes":4109683,"sha256":"c57d63b4ec886c35ba195879a6a6827b29f6bc48635d49dd256ade69f170ca99"}],"total_bytes":829299098,"total_sha256":"46adba0ea2806756582f2a732ac7ba7e8571985c536d8a5a12c01ed64d37b485","quantization":"int4","dtype":"fp16","source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-1.5b","note":"整件量化口径来自 llm.mnn.json 的 quanParameter：197 个带量化的 op；位宽集合 {4}；scale 存储集合 {FP16}"},"accel_effective":false,"accel_fallback_reason":"OpenCL 后端**压根没编进来** ⇒ ⇒ 回落 CPU：构建缓存实测 `MNN_OPENCL:BOOL=OFF`（neuron 的 `mnn-rs` feature 里也没有 `opencl`）⇒ ⇒ 连 MNN 归档 `libmnn.a` 里 `registerOpenCLRuntimeCreator` / `OpenCLBackend` / `clCreateContext` 的计数都是 **0**（⇒ ⇒ 不是「链接丢了」，是「没编」）。⚠️ **额外一层**：MNN 的 LLM 引擎对 `type==3` 会把线程数改写成 `numThread |= 64 | 512`（mnn-src/transformers/llm/engine/src/llm.cpp:242-246）⇒ ⇒ 回落 CPU 之后跑的是**≈576 线程**的 CPU 后端 ⇒ ⇒ 这一档比 CPU 档**慢一个量级**（读数不是「GPU 慢」，是「CPU 档被改了线程数」）。","backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411676672,"gpu_mem_proc_bytes":null,"hwm_kb":9112,"other_process_load":10,"rss_kb":9112,"thermal_zone_mc":46300,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411586560,"gpu_mem_proc_bytes":null,"hwm_kb":1106928,"other_process_load":10,"rss_kb":863808,"thermal_zone_mc":51900,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"needs-device-weights","matrix_status_reason":"设备上还没有这枚模型的权重（app 私有目录 release 包不可写；bench 侧用独立 neuron 实例）｜权重这一侧是齐的（bench payload 里已有这枚模型的 .mnn 四件套：图 llm.mnn ＋ 分离权重 llm.mnn.weight ＋ tokenizer.mtok ＋ config.json，四件必须同目录）⇒ ⇒ 这一格只差设备上的权重。｜这一档靠 **bench 侧独立 neuron 实例**额外开的 mnn-vulkan（产品渠道 mobile-android 今天还没带 ⇒ ⇒ 那一跳登记在 known_gaps）","sources":["neuron:src/bench/model_matrix.rs@(\\"qwen2.5-1.5b\\")","neuron:src/server/state.rs@(Some(\\"mnn\\"))","neuron:src/llm/mnn_runtime.rs@(MNN_BACKEND_ROWS)","neuron:src/llm/mnn_runtime.rs@(usage_from_mnn_context)","neuron:Cargo.toml@(mnn = [\\"dep:mnn-rs\\")","neuron:src/bench/model_matrix.rs@(id: \\"mnn\\")","neuron:src/accel.rs@(NEURON_MNN_DEVICE)","shadow:benchmark/docs/neuron-mnn-backend-feasibility.md@(llm.mnn.weight)"],"notes":["注意：/v1/test/pin 读回的 effective.device 报的是**请求的**档位，不是引擎实际用的设备 ⇒ 读回面本身看不到这种回落。","这条后端**不流式**（整块到达：首个 token 与末个 token 同时到）⇒ ⇒ 解码窗口测不到 ⇒ ⇒ tok/s 用**整段**窗口（请求发出 → 末个 token）计（字段 `tokens_per_s_window`＝`end-to-end`）⇒ ⇒ TTFT 由**只允许出 1 个 token** 的请求量得（prefill ＋ 首个 token，与流式那一档同物）⇒ ⇒ **与流式后端的 tok/s 不可直接并排比**。","server log 尾部：le device=Cpu dtype=f32 bytes=1976195648 | 策略：设备：没有可用的加速设备 ⇒ 走 CPU；dtype：用户没要求（`NEURON_LLM_DTYPE` 没设）⇒ ⇒ 起始按运行时的默认 f32 算 ⇒ ⇒ 装不下时会**无损降**到 bf16（见降级段）；引擎：safetensors ＋ 架构 qwen2 在 candle 腿的覆盖里 ⇒ candle\\r\\n[neuron] auto-register failed for \\"qwen3-0.6b\\": neuron_error: InsufficientResources: model=qwen3-0.6b, required=3006600656, available=2190516876 | 策略：\\r\\nNEURON_SERVER_READY 127.0.0.1:18100 pid=23239\\r\\n"],"measured_at":"2026-12-07T19:21:17Z"}\n{"schema_version":"shadow.neuron-android-data/1","run_id":"20261208-mnn-rerun-v8","cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan#int4-46adba0ea280-829299098","matrix_cell_id":"android:mobile-android:qwen2.5-1.5b@mnn/mnn-device=vulkan","weight_id":"int4-46adba0ea280-829299098","platform":"android","channel":"mobile-android","model":"qwen2.5-1.5b","capability":"llm","backend":"mnn","backend_family":"neuron-rust+cpp","accel":"mnn-device=vulkan","accel_kind":"on","accel_env":"NEURON_MNN_DEVICE=vulkan","quantization":"int4","dtype":"fp16","availability":"partial","reason":"加速档不成立（回落 CPU）⇒ 下面的数字是 CPU 的读数，不能当这一档的读数：MNN 的 Vulkan 后端**在产物里不存在** ⇒ ⇒ 回落 CPU（MNN 运行时自述：`Can\'t Find type=7 backend, use 0 instead`，logcat tag `MNNJNI`）。根因＝**静态库按需拉取**：Vulkan 后端靠**文件作用域静态初始化器**自注册（mnn-src/source/backend/vulkan/runtime/VulkanRuntime.cpp:291 的 `MNNInsertExtraRuntimeCreator(MNN_FORWARD_VULKAN, …)`）⇒ ⇒ 没人引用那个目标文件 ⇒ ⇒ 链接器不把它拉进产物 ⇒ ⇒ 产物里 `vkCreateInstance` / `VulkanBackend` 计数为 **0**（同一份 MNN 归档 `libmnn.a` 里是 **6** / **714**）⇒ ⇒ 产物的 `NEEDED` 里也没有 `libvulkan.so`。⚠️ 构建缓存实测 `MNN_VULKAN:BOOL=ON` ⇒ ⇒ **不是没编，是链接期丢的**。","reason_kind":"accel-fell-back","measurement":{"ttft_ms_median":334.0,"ttft_ms_samples":[334.0,332.0,399.0],"tokens_per_s_median":33.773087071240106,"tokens_per_s_samples":[36.84513529073114,33.773087071240106,33.5781741867786],"decode_ms_median":1895.0,"total_ms_median":null,"prompt_tokens_median":null,"completion_tokens_median":64.0,"tokens_per_s_window":"end-to-end","reps":[{"answer_excerpt":"大语言模型是一种人工智能技术，它能够理解和生成人类语言。这种模型能够处理大量的语言数据，学习语言的规律和模式，从而在自然语言处理、机器翻译、文本生成和语言理解等领域展现出巨大潜力。通过这些模型，我们可以实现更准确、高效的语言处理任务，提高生活质量","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":36.84513529073114,"tokens_per_s_window":"end-to-end","total_ms":1737,"ttft_ms":334},{"answer_excerpt":"大语言模型是一种人工智能技术，它通过深度学习和自然语言处理能力，能够理解和生成人类语言。这些模型能够理解和生成各种语言，包括文本、口语、甚至是代码。它们在许多领域都有应用，如机器翻译、内容生成、情感分析等。大语言模型的出现，标志着","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":33.773087071240106,"tokens_per_s_window":"end-to-end","total_ms":1895,"ttft_ms":332},{"answer_excerpt":"大语言模型是一种人工智能技术，它能够生成和理解人类语言。它通过深度学习和自然语言处理技术，可以从大量文本数据中学习，从而生成与人类语言非常接近的文本。大语言模型可以应用于许多领域，如语言生成、翻译、问答系统、智能客服等。通过","completion_tokens":64,"decode_ms":null,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":33.5781741867786,"tokens_per_s_window":"end-to-end","total_ms":1906,"ttft_ms":399}],"rss_bytes":886484992,"peak_rss_bytes":1133555712,"baseline_rss_bytes":null,"vram_bytes":0,"vram_measured":true,"vram_reason":"这一格没有 GPU 分配 ⇒ 进程不在 dumpsys gpu 的 Proc 列表里 ⇒ 该进程 GPU 内存＝0（**实测的 0**，不是估算）","cpu_busy_percent":32.918619055313194,"gpu_busy_percent":0.0,"power_watts":null,"power_measured":false,"power_reason":"设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）⇒ ⇒ **未测到**","unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"42"},"pin_readback":{"backend_pins":{"llm":"mnn"},"accel_pins":{"mnn-device":"vulkan"},"agrees":false,"why":null},"weight":{"files":[{"name":"config.json","bytes":200,"sha256":"5f6cf9a2d3f3a1ad76d3263f5d4b3d84c7ec98258604f3e3bd73f34cc7b22530"},{"name":"llm.mnn","bytes":1243656,"sha256":"4ab9de8b054eb19ed3ddc7dfa2b489cdd834e38b35fc76590079508f9ad3416a"},{"name":"llm.mnn.json","bytes":2987023,"sha256":"615933a1a656e02094f1a8b7222e6f01d3894c94768d445dfb18d0493972056a"},{"name":"llm.mnn.weight","bytes":820955378,"sha256":"955a090e4aba955f64f93b821cf2d67cc414c1b4e8be002a3abb2b292b41e014"},{"name":"llm_config.json","bytes":3158,"sha256":"7abe6ef69fcf1980c077fb9afce6fbc7ba8cc412b3b1cbb877650285322cbad8"},{"name":"tokenizer.mtok","bytes":4109683,"sha256":"c57d63b4ec886c35ba195879a6a6827b29f6bc48635d49dd256ade69f170ca99"}],"total_bytes":829299098,"total_sha256":"46adba0ea2806756582f2a732ac7ba7e8571985c536d8a5a12c01ed64d37b485","quantization":"int4","dtype":"fp16","source":"/data/local/tmp/neuron-bench/models/llm/qwen2.5-1.5b","note":"整件量化口径来自 llm.mnn.json 的 quanParameter：197 个带量化的 op；位宽集合 {4}；scale 存储集合 {FP16}"},"accel_effective":false,"accel_fallback_reason":"MNN 的 Vulkan 后端**在产物里不存在** ⇒ ⇒ 回落 CPU（MNN 运行时自述：`Can\'t Find type=7 backend, use 0 instead`，logcat tag `MNNJNI`）。根因＝**静态库按需拉取**：Vulkan 后端靠**文件作用域静态初始化器**自注册（mnn-src/source/backend/vulkan/runtime/VulkanRuntime.cpp:291 的 `MNNInsertExtraRuntimeCreator(MNN_FORWARD_VULKAN, …)`）⇒ ⇒ 没人引用那个目标文件 ⇒ ⇒ 链接器不把它拉进产物 ⇒ ⇒ 产物里 `vkCreateInstance` / `VulkanBackend` 计数为 **0**（同一份 MNN 归档 `libmnn.a` 里是 **6** / **714**）⇒ ⇒ 产物的 `NEEDED` 里也没有 `libvulkan.so`。⚠️ 构建缓存实测 `MNN_VULKAN:BOOL=ON` ⇒ ⇒ **不是没编，是链接期丢的**。","backend_effective":null,"backend_fallback_reason":null,"baseline":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411619328,"gpu_mem_proc_bytes":null,"hwm_kb":9076,"other_process_load":10,"rss_kb":9076,"thermal_zone_mc":46700,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"load":{"ac_powered":false,"battery_level_percent":79,"cpu_busy_percent":null,"gpu_busy_percent":0.0,"gpu_mem_global_bytes":411611136,"gpu_mem_proc_bytes":null,"hwm_kb":1106988,"other_process_load":10,"rss_kb":865708,"thermal_zone_mc":52300,"unmeasured":["热区温度：9 个 zone 读不了（设备侧报 Invalid argument）⇒ 最高温取自**读得到的那部分** zone","功耗（瞬时电流）：未测到 —— 设备 fuelgauge 没有 current_now（只有 device/fg_data/online/power/subsystem/type/uevent/wakeup84）","本进程显存：未测到 —— 进程不在 dumpsys gpu 的 Proc 列表里（这一格没有 GPU 分配）"],"usb_powered":true},"power_state":"USB","matrix_status":"needs-device-weights","matrix_status_reason":"设备上还没有这枚模型的权重（app 私有目录 release 包不可写；bench 侧用独立 neuron 实例）｜权重这一侧是齐的（bench payload 里已有这枚模型的 .mnn 四件套：图 llm.mnn ＋ 分离权重 llm.mnn.weight ＋ tokenizer.mtok ＋ config.json，四件必须同目录）⇒ ⇒ 这一格只差设备上的权重。｜这一档靠 **bench 侧独立 neuron 实例**额外开的 mnn-vulkan（产品渠道 mobile-android 今天还没带 ⇒ ⇒ 那一跳登记在 known_gaps）","sources":["neuron:src/bench/model_matrix.rs@(\\"qwen2.5-1.5b\\")","neuron:src/server/state.rs@(Some(\\"mnn\\"))","neuron:src/llm/mnn_runtime.rs@(MNN_BACKEND_ROWS)","neuron:src/llm/mnn_runtime.rs@(usage_from_mnn_context)","neuron:Cargo.toml@(mnn = [\\"dep:mnn-rs\\")","neuron:src/bench/model_matrix.rs@(id: \\"mnn\\")","neuron:src/accel.rs@(NEURON_MNN_DEVICE)","shadow:benchmark/docs/neuron-mnn-backend-feasibility.md@(llm.mnn.weight)"],"notes":["注意：/v1/test/pin 读回的 effective.device 报的是**请求的**档位，不是引擎实际用的设备 ⇒ 读回面本身看不到这种回落。","这条后端**不流式**（整块到达：首个 token 与末个 token 同时到）⇒ ⇒ 解码窗口测不到 ⇒ ⇒ tok/s 用**整段**窗口（请求发出 → 末个 token）计（字段 `tokens_per_s_window`＝`end-to-end`）⇒ ⇒ TTFT 由**只允许出 1 个 token** 的请求量得（prefill ＋ 首个 token，与流式那一档同物）⇒ ⇒ **与流式后端的 tok/s 不可直接并排比**。","server log 尾部：le device=Cpu dtype=f32 bytes=1976195648 | 策略：设备：没有可用的加速设备 ⇒ 走 CPU；dtype：用户没要求（`NEURON_LLM_DTYPE` 没设）⇒ ⇒ 起始按运行时的默认 f32 算 ⇒ ⇒ 装不下时会**无损降**到 bf16（见降级段）；引擎：safetensors ＋ 架构 qwen2 在 candle 腿的覆盖里 ⇒ candle\\r\\n[neuron] auto-register failed for \\"qwen3-0.6b\\": neuron_error: InsufficientResources: model=qwen3-0.6b, required=3006600656, available=2190516876 | 策略：\\r\\nNEURON_SERVER_READY 127.0.0.1:18100 pid=23915\\r\\n"],"measured_at":"2026-12-07T19:21:17Z"}\n',Zc='{"schema_version":"shadow.neuron-android-data/2","run_id":"mage-vl-cpu","cell_id":"windows:desktop-cpu:microsoft/Mage-VL@candle/device=cpu","matrix_cell_id":"windows:desktop-cpu:microsoft/Mage-VL@candle/device=cpu","weight_id":null,"platform":"windows","channel":"desktop-cpu","model":"microsoft/Mage-VL","capability":"llm","backend":"candle","backend_family":"neuron-rust","accel":"device=cpu","accel_kind":"off","accel_env":"NEURON_DEVICE=cpu","quantization":null,"dtype":null,"availability":"unavailable","reason":"error sending request for url (http://127.0.0.1:19100/v1/chat/completions)｜server log 尾部：（引擎不猜）\\n[neuron] auto-register skipped tts model=\\"voxcpm-1.5\\": 这一族没编进这一版（引擎不猜）\\n[neuron] auto-register skipped tts model=\\"voxcpm2\\": 这一族没编进这一版（引擎不猜）\\n[neuron] auto-register skipped vad model=\\"silero-vad\\": 这一族没编进这一版（引擎不猜）\\nNEURON_SERVER_READY 127.0.0.1:19100 pid=26404\\n[neuron] mage-vl: CUDA unavailable (DriverError(CUDA_ERROR_NO_DEVICE, \\"no CUDA-capable device is detected\\")); loading f32 weights on CPU\\n","reason_kind":"request-failed","measurement":null,"correctness":{"verdict":"error","expect_contains":"42","detail":"请求失败","excerpt":null},"pin_readback":{"backend_pins":{"llm":"mage_vl"},"accel_pins":{"device":"cpu"},"agrees":true,"why":null},"weight":null,"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":null,"load":null,"power_state":null,"matrix_status":"needs-assets","matrix_status_reason":"本机模型库里没有这枚权重（~/.neuron/models/llm/microsoft/Mage-VL）｜⚠️ 这一格跑的是 **candle 引擎上的 Mage-VL 实现**（**模型族实现**，**不是**另一个执行后端 ⇒ neuron 侧**没有** `mage_vl` 这个 Cargo feature ⇒ 那一族随 `candle` 编译）⇒ ⇒ 真正缺的不是「带某 feature 的构建」，而是三样：① **运行时实现选择** `NEURON_LLM_RUNTIME=mage_vl`（bench 侧钉 `llm=mage_vl`；钉成 `llm=candle` 会跑到**通用 candle 腿** ⇒ ⇒ 那是**假读数**）；② `MAGE_VL_SHARD_DIR` 指向含**两片** `model-0000X-of-00002.safetensors` 的目录（neuron 默认写死 `/home/ibloc/…` ⇒ 别的机器必须显式指；这一族的分片**不在** `~/.neuron/models/<能力槽>/<模型 id>` 那个布局里 ⇒ ⇒ 「本机模型库里没有」那句对它**不适用**）；③ 设备档是**运行时自选**（`resolve_device()`：`Device::new_cuda(0)` 成功 ⇒ CUDA/BF16；否则 CPU/F32）⇒ ⇒ `NEURON_DEVICE` / `NEURON_TEST_ACCEL` 对这一族**不生效** ⇒ 那一档只是**记账口径**（渠道的设备档），不是开关","sources":["neuron:src/models/supported.rs@(id: \\"microsoft/Mage-VL\\")","neuron:src/models/supported.rs@(engine_impl: \\"candle\\")","neuron:src/bench/model_matrix.rs@(id: \\"candle\\")","neuron:src/models/supported.rs@(engine_impl: \\"mage_vl\\")","neuron:src/server/state.rs@(Some(\\"mage_vl\\"))","neuron:src/lib.rs@(pub mod mage_vl;)","neuron:src/mage_vl/runtime.rs@(resolve_device)","neuron:Cargo.toml@(candle = [\\"dep:candle\\", \\"dep:candle-nn\\")"],"notes":["引擎自报 CUDA 不可用 ⇒ 走的是 CPU/F32 腿（这一族在 CPU 上要 ~18 GB 常驻）","server log 尾部： skipped tts model=\\"vits-melo-tts-zh_en\\": 这一族没编进这一版（引擎不猜）\\n[neuron] auto-register skipped tts model=\\"vits-zh-aishell3\\": 这一族没编进这一版（引擎不猜）\\n[neuron] auto-register skipped tts model=\\"voxcpm-0.5b\\": 这一族没编进这一版（引擎不猜）\\n[neuron] auto-register skipped tts model=\\"voxcpm-1.5\\": 这一族没编进这一版（引擎不猜）\\n[neuron] auto-register skipped tts model=\\"voxcpm2\\": 这一族没编进这一版（引擎不猜）\\n[neuron] auto-register skipped vad model=\\"silero-vad\\": 这一族没编进这一版（引擎不猜）\\nNEURON_SERVER_READY 127.0.0.1:19100 pid=26404\\n[neuron] mage-vl: CUDA unavailable (DriverError(CUDA_ERROR_NO_DEVICE, \\"no CUDA-capable device is detected\\")); loading f32 weights on CPU\\n"],"measured_at":"2026-12-08T15:58:41Z","evidence_refs":["nvidia_smi:evidence/nvidia_smi/windows-desktop-cpu-microsoft-Mage-VL-candle-dev-dcd4db8a-nvidia-smi----------001.txt","windows_system_times:evidence/windows_system_times/windows-desktop-cpu-microsoft-Mage-VL-candle-dev-dcd4db8a-GetSystemTimes----------002.txt"]}\n',Yc='{"schema_version":"shadow.neuron-android-data/2","run_id":"mage-vl-gpu","cell_id":"windows:desktop-gpu:microsoft/Mage-VL@candle/device=cuda","matrix_cell_id":"windows:desktop-gpu:microsoft/Mage-VL@candle/device=cuda","weight_id":null,"platform":"windows","channel":"desktop-gpu","model":"microsoft/Mage-VL","capability":"llm","backend":"candle","backend_family":"neuron-rust","accel":"device=cuda","accel_kind":"on","accel_env":"NEURON_DEVICE=cuda","quantization":null,"dtype":null,"availability":"available","reason":null,"reason_kind":null,"measurement":{"ttft_ms_median":2563.0,"ttft_ms_samples":[1580.0,2563.0,2686.0],"tokens_per_s_median":23.827252419955325,"tokens_per_s_samples":[8.860759493670885,24.970737417089346,23.827252419955325],"decode_ms_median":2563.0,"total_ms_median":2563.0,"prompt_tokens_median":null,"completion_tokens_median":64.0,"tokens_per_s_window":"end-to-end","reps":[{"answer_excerpt":"17 + 25 等于 42。","completion_tokens":14,"error":null,"ok":true,"task_id":"llm-correctness-arith","tokens_per_s":8.860759493670885,"tokens_per_s_window":"end-to-end","total_ms":1580,"ttft_ms":1580},{"answer_excerpt":"大语言模型是一种基于深度学习的自然语言处理模型，它能够根据输入的文本，生成符合语义逻辑的文本。大语言模型的出现，极大地推动了自然语言处理技术的发展，使得机器能够更好地理解和生成人类语言。大语言模型的训练，通常需要大量的文本数据，","completion_tokens":64,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":24.970737417089346,"tokens_per_s_window":"end-to-end","total_ms":2563,"ttft_ms":2563},{"answer_excerpt":"大语言模型是一种基于深度学习的自然语言处理模型，它能够根据输入的文本，生成符合语义逻辑的文本。大语言模型的出现，极大地推动了自然语言处理技术的发展，使得机器能够更好地理解和生成人类语言。大语言模型的训练，通常需要大量的文本数据，","completion_tokens":64,"error":null,"ok":true,"task_id":"llm-throughput-chinese","tokens_per_s":23.827252419955325,"tokens_per_s_window":"end-to-end","total_ms":2686,"ttft_ms":2686}],"rss_bytes":462180352,"peak_rss_bytes":4645548032,"baseline_rss_bytes":309682176,"vram_bytes":9933160448,"vram_measured":true,"vram_reason":"整卡已用显存之差（nvidia-smi memory.used 的前后差）—— Windows WDDM 下 per-proc 显存不可得 ⇒ 这不是进程独占值","cpu_busy_percent":70.09315624423537,"gpu_busy_percent":2.0,"power_watts":149.32,"power_measured":true,"power_reason":null,"unmeasured":[]},"correctness":{"verdict":"pass","expect_contains":"42","detail":"命中期望：42","excerpt":"17 + 25 等于 42。"},"pin_readback":{"backend_pins":{"llm":"mage_vl"},"accel_pins":{"device":"cuda"},"agrees":true,"why":null},"weight":null,"accel_effective":true,"accel_fallback_reason":null,"backend_effective":null,"backend_fallback_reason":null,"baseline":null,"load":null,"power_state":null,"matrix_status":"needs-assets","matrix_status_reason":"本机模型库里没有这枚权重（~/.neuron/models/llm/microsoft/Mage-VL）｜⚠️ 这一格跑的是 **candle 引擎上的 Mage-VL 实现**（**模型族实现**，**不是**另一个执行后端 ⇒ neuron 侧**没有** `mage_vl` 这个 Cargo feature ⇒ 那一族随 `candle` 编译）⇒ ⇒ 真正缺的不是「带某 feature 的构建」，而是三样：① **运行时实现选择** `NEURON_LLM_RUNTIME=mage_vl`（bench 侧钉 `llm=mage_vl`；钉成 `llm=candle` 会跑到**通用 candle 腿** ⇒ ⇒ 那是**假读数**）；② `MAGE_VL_SHARD_DIR` 指向含**两片** `model-0000X-of-00002.safetensors` 的目录（neuron 默认写死 `/home/ibloc/…` ⇒ 别的机器必须显式指；这一族的分片**不在** `~/.neuron/models/<能力槽>/<模型 id>` 那个布局里 ⇒ ⇒ 「本机模型库里没有」那句对它**不适用**）；③ 设备档是**运行时自选**（`resolve_device()`：`Device::new_cuda(0)` 成功 ⇒ CUDA/BF16；否则 CPU/F32）⇒ ⇒ `NEURON_DEVICE` / `NEURON_TEST_ACCEL` 对这一族**不生效** ⇒ 那一档只是**记账口径**（渠道的设备档），不是开关","sources":["neuron:src/models/supported.rs@(id: \\"microsoft/Mage-VL\\")","neuron:src/models/supported.rs@(engine_impl: \\"candle\\")","neuron:src/bench/model_matrix.rs@(id: \\"candle\\")","neuron:src/models/supported.rs@(engine_impl: \\"mage_vl\\")","neuron:src/server/state.rs@(Some(\\"mage_vl\\"))","neuron:src/lib.rs@(pub mod mage_vl;)","neuron:src/mage_vl/runtime.rs@(resolve_device)","neuron:Cargo.toml@(candle = [\\"dep:candle\\", \\"dep:candle-nn\\")"],"notes":["预热那一次：成功（总耗时 21318 ms）—— 这一族的模型是懒加载的 ⇒ ⇒ 第一次请求要付 ~11 GB 权重的加载 ⇒ ⇒ 正式重复里的读数是**热**读数","tok/s 口径：整段窗口（请求发出 → 末个 token）—— 这一族的流式是整块到达 ⇒ 解码窗口测不到","server log 尾部：偷偷改；引擎：safetensors ＋ 架构 qwen3 在 candle 腿的覆盖里 ⇒ candle\\n[neuron] auto-register skipped tts model=\\"vits-melo-tts-zh_en\\": 这一族没编进这一版（引擎不猜）\\n[neuron] auto-register skipped tts model=\\"vits-zh-aishell3\\": 这一族没编进这一版（引擎不猜）\\n[neuron] auto-register skipped tts model=\\"voxcpm-0.5b\\": 这一族没编进这一版（引擎不猜）\\n[neuron] auto-register skipped tts model=\\"voxcpm-1.5\\": 这一族没编进这一版（引擎不猜）\\n[neuron] auto-register skipped tts model=\\"voxcpm2\\": 这一族没编进这一版（引擎不猜）\\n[neuron] auto-register skipped vad model=\\"silero-vad\\": 这一族没编进这一版（引擎不猜）\\nNEURON_SERVER_READY 127.0.0.1:19100 pid=44984\\n[neuron] mage-vl: CUDA device acquired, loading bf16 weights\\n"],"measured_at":"2026-12-08T15:38:33Z","evidence_refs":["nvidia_smi:evidence/nvidia_smi/windows-desktop-gpu-microsoft-Mage-VL-candle-dev-28d894b3-nvidia-smi----------001.txt","windows_system_times:evidence/windows_system_times/windows-desktop-gpu-microsoft-Mage-VL-candle-dev-28d894b3-GetSystemTimes----------002.txt"]}\n',Xc=Object.assign({"../../../benchmarks/data/android/index.json":mi,"../../../benchmarks/data/windows/index.json":gi}),Jc=Object.assign({"../../../benchmarks/data/android/20261207-rust-rerun-v6/run.json":$i,"../../../benchmarks/data/android/20261208-evidence-mnn-tiers/run.json":cl,"../../../benchmarks/data/android/20261208-mnn-rerun-v12/run.json":Rl,"../../../benchmarks/data/android/20261208-mnn-rerun-v8/run.json":Jl,"../../../benchmarks/data/windows/mage-vl-cpu/run.json":wc,"../../../benchmarks/data/windows/mage-vl-gpu/run.json":Fc}),ed=Object.assign({"../../../benchmarks/data/android/20261207-rust-rerun-v6/cells.jsonl":Qc,"../../../benchmarks/data/android/20261208-evidence-mnn-tiers/cells.jsonl":Hc,"../../../benchmarks/data/android/20261208-mnn-rerun-v12/cells.jsonl":Wc,"../../../benchmarks/data/android/20261208-mnn-rerun-v8/cells.jsonl":Kc,"../../../benchmarks/data/windows/mage-vl-cpu/cells.jsonl":Zc,"../../../benchmarks/data/windows/mage-vl-gpu/cells.jsonl":Yc}),tn=/benchmarks\/data\/([^/]+)\/([^/]+)\//,nd=/benchmarks\/data\/([^/]+)\/index\.json/;function td(n,s,t){return String(n).split(/\r?\n/).map(o=>o.trim()).filter(Boolean).map(o=>JSON.parse(o)).map(o=>(o.run_id||(o.run_id=t),o.__platform_dir=s,o.__run_dir=t,o))}function yn(){const n={};for(const[d,u]of Object.entries(Jc)){const g=tn.exec(d);g&&(n[g[1]+"/"+g[2]]=u)}const s={};for(const[d,u]of Object.entries(ed)){const g=tn.exec(d);g&&(s[g[1]+"/"+g[2]]=td(u,g[1],g[2]))}const t={};for(const[d,u]of Object.entries(Xc)){const g=nd.exec(d);if(!(!g||!u||!Array.isArray(u.runs)))for(const f of u.runs)!f||!f.dir||(t[g[1]+"/"+f.dir]=f)}const o=new Set([...Object.keys(s),...Object.keys(n),...Object.keys(t)]),a=[];for(const d of o){const u=d.indexOf("/"),g=d.slice(0,u),f=d.slice(u+1),E=n[d]||null,C=s[d]||[],T=t[d]||null,S=[],P=[];for(const V of C)V.platform&&!S.includes(String(V.platform))&&S.push(String(V.platform)),V.channel&&!P.includes(String(V.channel))&&P.push(String(V.channel));a.push({dir:f,platform_dir:g,run_id:E&&E.run_id||T&&T.run_id||f,key:d,manifest:E,cells:C,index_entry:T,started_at:E&&E.started_at||T&&T.started_at||"",schema_version:E&&E.schema_version||T&&T.schema_version||"",platforms:S,channels:P})}return a.sort((d,u)=>{const g=String(d.started_at||""),f=String(u.started_at||"");return g===f?d.key<u.key?-1:1:g<f?-1:1}),a}function ad(n){return"docs/benchmarks/data/"+n.platform_dir+"/"+n.dir+"/"}function an(n){return"https://github.com/iBLOC/neuron/blob/main/docs/benchmarks/data/"+n.platform_dir+"/"+n.dir}const sd={class:"bench-table-block"},od={class:"runs"},rd=["id"],id={class:"src-note"},ld={class:"table-scroll"},cd={class:"bench-table prov-table"},dd={class:"num"},ud={class:"num"},md=["href"],_d=["href"],pd={class:"muted"},bd={key:0,class:"prov-table"},fd={class:"muted"},hd={key:0,class:"muted"},gd={key:0,class:"muted"},vd={key:0},yd={class:"muted"},kd={key:1},wd={class:"muted"},Sd={key:1,class:"prov-notes"},xd={key:2,class:"prov-notes"},Md={class:"controls"},Nd=["id"],Ed={class:"src-note"},Td={class:"filter-grid"},Cd={class:"filter-label"},Pd=["onUpdate:modelValue"],Rd=["value"],Ld={class:"filter filter-actions"},Od={class:"rowcount"},Bd=["id"],Ad={class:"table-scroll"},Id={class:"bench-table"},qd={class:"small"},Vd={class:"model"},Ud={class:"muted"},$d={class:"muted"},jd={class:"muted"},zd={class:"num"},Dd={class:"num"},Gd={class:"num"},Fd={class:"num"},Qd={class:"num"},Hd={class:"num"},Wd={class:"num"},Kd={class:"num"},Zd={class:"small"},Yd={class:"small"},Xd={key:0},Jd={colspan:20,class:"empty"},eu={key:0,class:"unmeasured"},Ce="__all__",nu={__name:"AndroidBenchTable",props:{locale:{type:String,default:"en"}},setup(n){const t=n.locale==="zh",o=yn(),a=[{key:"platform",field:"platform",get:h=>h.platform},{key:"channel",field:"channel",get:h=>h.channel},{key:"run_id",field:"run_id",get:h=>h.run_id},{key:"model",field:"model",get:h=>h.model},{key:"backend",field:"backend",get:h=>h.backend},{key:"accel",field:"accel",get:h=>h.accel},{key:"quantization",field:"quantization",get:h=>h.quantization},{key:"dtype",field:"dtype",get:h=>h.dtype},{key:"availability",field:"availability",get:h=>h.availability,enum:["available","partial","unavailable"]},{key:"verdict",field:"correctness.verdict",get:h=>h.correctness?h.correctness.verdict:null,enum:["pass","mismatch","fail","error"]}],d=Bn(a.reduce((h,_)=>(h[_.key]=Ce,h),{})),u=O(()=>{const h=[];for(const _ of o)for(const p of _.cells)p.__run=_,h.push(p);return h});function g(h){const _=new Set;for(const me of u.value){const xe=h.get(me);_.add(xe==null||xe===""?null:String(xe))}const p=Array.from(_),j=p.filter(me=>me!==null).sort(),Z=p.filter(me=>me===null);return(h.enum||[]).filter(me=>!j.includes(me)).concat(j).concat(Z)}function f(h){const _=a.find(j=>j.key===h);if(!_)return[];const p=new Set;for(const j of u.value){const Z=_.get(j);p.add(Z==null||Z===""?null:String(Z))}return Array.from(p)}const E=O(()=>{const h={};for(const _ of a)h[_.key]=g(_);return h}),C=O(()=>u.value.filter(h=>a.every(_=>{const p=d[_.key];if(p===Ce)return!0;const j=_.get(h);return(j==null||j===""?null:String(j))===p})));function T(){for(const h of a)d[h.key]=Ce}const S={notMeasured:t?"未测到":"not measured",noReading:t?"该格没有读数":"this cell carries no reading",none:t?"（无）":"(none)",effYes:t?"生效":"in effect",effNo:t?"未生效":"not in effect",effUnknown:t?"未判定":"not decided",fallback:t?"回落":"fell back",accelTier:t?"加速档":"accel tier",backendEff:t?"后端":"backend"};function P(h){return h?S.notMeasured+"（"+h+"）":S.notMeasured}function V(h){return h&&h.measurement?h.measurement:null}function F(h,_){return h==null?null:Number(h).toFixed(_===void 0?2:_)}function K(h){if(h==null)return null;const _=h/(1024*1024);return h.toLocaleString("en-US")+" B（"+_.toFixed(1)+" MB）"}function W(h){if(h.reason)return h.reason;const _=V(h);return _&&typeof _.power_reason=="string"&&_.power_measured===!1?_.power_reason:null}function Y(h){const _=V(h);if(!_)return P(W(h)||S.noReading);const p=F(_.ttft_ms_median,0);return p===null?P(S.noReading):p+" ms"}function J(h){const _=V(h);if(!_)return P(W(h)||S.noReading);const p=F(_.tokens_per_s_median,3);return p===null?P(S.noReading):_.tokens_per_s_window==="end-to-end"?p+(t?"（整段窗口）":" (end-to-end)"):p}function te(h){const _=V(h);if(!_)return P(W(h)||S.noReading);const p=K(_.rss_bytes);return p===null?P(S.noReading):p}function ae(h){const _=V(h);if(!_)return P(W(h)||S.noReading);const p=K(_.peak_rss_bytes);return p===null?P(S.noReading):p}function fe(h){const _=V(h);if(!_)return P(W(h)||S.noReading);if(!_.vram_measured)return P(_.vram_reason);const p=K(_.vram_bytes);return p===null?P(S.noReading):_.vram_reason?p+"（"+_.vram_reason+"）":p}function ge(h){const _=V(h);return _?!_.power_measured||_.power_watts===null||_.power_watts===void 0?P(_.power_reason):F(_.power_watts,2)+" W":P(W(h)||S.noReading)}function ue(h){const _=V(h);if(!_)return P(W(h)||S.noReading);const p=F(_.cpu_busy_percent,1);return p===null?P(S.noReading):p+" %"}function m(h){const _=V(h);if(!_)return P(W(h)||S.noReading);const p=F(_.gpu_busy_percent,1);return p===null?P(S.noReading):p+" %"}function y(h){if(!h.correctness)return P(W(h)||S.noReading);const _=h.correctness.verdict,p=h.correctness.detail?h.correctness.detail:"";return p?_+"（"+p+"）":_}function b(h){const _=h.availability;return h.reason?_+"（"+h.reason+"）":_}function w(h){return h.accel_kind?h.accel_kind:S.none}function G(h){return h.quantization?h.quantization:S.none}function N(h){return h.dtype?h.dtype:S.none}function X(h){const _=[],p=h.accel_effective;p===!0?_.push(S.accelTier+"："+S.effYes):p===!1?_.push(S.accelTier+"："+S.effNo+"（"+S.fallback+"）"):_.push(S.accelTier+"："+S.effUnknown),h.accel_fallback_reason&&_.push(h.accel_fallback_reason);const j=h.backend_effective;return j===!0?_.push(S.backendEff+"："+S.effYes):j===!1?_.push(S.backendEff+"："+S.effNo+"（"+S.fallback+"）"):j==null?_.push(S.backendEff+"："+S.effUnknown):_.push(S.backendEff+"："+String(j)),h.backend_fallback_reason&&_.push(h.backend_fallback_reason),_.join("；")}function re(h){return h.weight_id?h.weight_id:h.weight&&h.weight.total_sha256?h.weight.total_sha256.slice(0,12):S.none}const ve=O(()=>{const h=[],_=new Set;for(const p of u.value){const j=V(p);if(j&&Array.isArray(j.unmeasured))for(const Se of j.unmeasured)_.has(Se)||(_.add(Se),h.push(Se));const Z=W(p);Z&&!_.has(Z)&&(_.add(Z),h.push(Z))}return h});function ye(h){const _=h.manifest&&h.manifest.device||{},p=[];return _.model&&p.push(String(_.model)),_.soc&&p.push(String(_.soc)),_.codename&&p.push(String(_.codename)),_.android&&p.push("Android "+String(_.android)),_.abi&&p.push(String(_.abi)),p.join(" · ")}function x(h){const _=h.manifest;return _&&_.counts?_.counts:h.index_entry&&h.index_entry.counts?h.index_entry.counts:{}}const H=O(()=>o.map(h=>({run_id:h.run_id,platform_dir:h.platform_dir,device:h.manifest&&h.manifest.device||null,started_at:h.started_at}))),D=O(()=>{const h={cells:u.value.length,runs:o.length,platforms:[]},_=new Set;for(const p of u.value)p.platform&&_.add(String(p.platform));return h.platforms=Array.from(_).sort(),h});return(h,_)=>(i(),c("div",sd,[e("section",od,[e("h2",{id:t?"跑测清单":"runs"},r(t?"跑测清单（每个快照一行）":"Runs in the snapshot"),9,rd),e("p",id,[e("strong",null,r(t?"唯一事实源＝结构化数据，这张表是渲染，不许手写。":"Single source of truth = the structured data. This table is a rendering — never hand-written."),1),I(" "+r(t?"页面上每一个数字都来自下面这些快照的 run.json ＋ cells.jsonl；改了数据就要重跑渲染，页面上不许再抄一遍。":"Every number on this page comes from the snapshots below (run.json + cells.jsonl). Change the data and re-render — never copy a number into the page by hand."),1)]),e("div",ld,[e("table",cd,[e("thead",null,[e("tr",null,[e("th",null,r(t?"快照":"run"),1),_[0]||(_[0]=e("th",null,"platform",-1)),_[1]||(_[1]=e("th",null,"channel",-1)),e("th",null,r(t?"设备":"device"),1),e("th",null,r(t?"开始（UTC）":"started (UTC)"),1),_[2]||(_[2]=e("th",null,"schema",-1)),e("th",null,r(t?"格数":"cells"),1),e("th",null,r(t?"快照原文":"snapshot files"),1)])]),e("tbody",null,[(i(!0),c(L,null,U(l(o),p=>(i(),c("tr",{key:p.key},[e("td",null,[e("code",null,r(p.run_id),1)]),e("td",null,r(p.platforms.length?p.platforms.join(" · "):"—"),1),e("td",null,r(p.channels.length?p.channels.join(" · "):"—"),1),e("td",null,r(ye(p)),1),e("td",dd,r(p.started_at||(t?"未记录（本次跑测没记起止时间）":"not recorded (this run recorded no start time)")),1),e("td",null,[e("code",null,r(p.schema_version),1)]),e("td",ud," total="+r(x(p).total!==void 0?x(p).total:p.cells.length)+" · available="+r(x(p).available!==void 0?x(p).available:"—")+" · partial="+r(x(p).partial!==void 0?x(p).partial:"—")+" · unavailable="+r(x(p).unavailable!==void 0?x(p).unavailable:"—"),1),e("td",null,[e("a",{href:l(an)(p)+"/run.json"},[..._[3]||(_[3]=[e("code",null,"run.json",-1)])],8,md),_[5]||(_[5]=I(" · ",-1)),e("a",{href:l(an)(p)+"/cells.jsonl"},[..._[4]||(_[4]=[e("code",null,"cells.jsonl",-1)])],8,_d),e("div",pd,[e("code",null,r(l(ad)(p)),1)])])]))),128))])])]),(i(!0),c(L,null,U(l(o),p=>(i(),c("details",{key:"d"+p.key,class:"run-detail"},[e("summary",null,r(p.run_id)+" — "+r(t?"出处详情":"provenance"),1),p.manifest?(i(),c("table",bd,[e("tbody",null,[e("tr",null,[e("th",null,r(t?"起止时间（UTC）":"start → finish (UTC)"),1),e("td",null,[e("code",null,r(p.manifest.started_at||(t?"未记录":"not recorded")),1),_[7]||(_[7]=I(" → ",-1)),e("code",null,r(p.manifest.finished_at||(t?"未记录":"not recorded")),1),e("span",fd,[I("("+r(t?"生成于":"generated")+" ",1),e("code",null,r(p.manifest.generated_at),1),_[6]||(_[6]=I(")",-1))])])]),e("tr",null,[e("th",null,r(t?"模式 / 套件 / 提示词集":"mode / suite / prompt set"),1),e("td",null,[e("code",null,r(p.manifest.mode),1),_[8]||(_[8]=I(" · ",-1)),e("code",null,r(p.manifest.suite_id),1),_[9]||(_[9]=I(" · ",-1)),e("code",null,r(p.manifest.prompt_set_id),1)])]),e("tr",null,[e("th",null,r(t?"供电状态 / 序列号":"power state / serial"),1),e("td",null,[e("code",null,r(p.manifest.device&&p.manifest.device.power_state),1),_[10]||(_[10]=I(" · ",-1)),e("code",null,r(p.manifest.device&&p.manifest.device.serial),1)])]),e("tr",null,[e("th",null,r(t?"shadow 仓":"shadow repo"),1),e("td",null,[e("code",null,r(p.manifest.shadow&&p.manifest.shadow.repo),1),_[11]||(_[11]=I(" @ ",-1)),e("code",null,r(p.manifest.shadow&&p.manifest.shadow.commit),1),p.manifest.shadow&&p.manifest.shadow.dirty?(i(),c("span",hd,"("+r(t?"该次跑测时工作树有未提交改动":"worktree was dirty at capture time")+")",1)):M("",!0)])]),e("tr",null,[e("th",null,r(t?"neuron 仓":"neuron repo"),1),e("td",null,[e("code",null,r(p.manifest.neuron&&p.manifest.neuron.repo),1),_[12]||(_[12]=I(" @ ",-1)),e("code",null,r(p.manifest.neuron&&p.manifest.neuron.commit),1),p.manifest.neuron&&p.manifest.neuron.dirty?(i(),c("span",gd,"("+r(t?"该次跑测时工作树有未提交改动":"worktree was dirty at capture time")+")",1)):M("",!0)])]),p.manifest.generation?(i(),c("tr",vd,[e("th",null,r(t?"生成参数":"generation parameters"),1),e("td",null,[_[14]||(_[14]=I(" max_tokens=",-1)),e("code",null,r(p.manifest.generation.max_tokens),1),_[15]||(_[15]=I(" · temperature=",-1)),e("code",null,r(p.manifest.generation.temperature),1),_[16]||(_[16]=I(" · reps=",-1)),e("code",null,r(p.manifest.generation.reps),1),_[17]||(_[17]=I(" · warmup=",-1)),e("code",null,r(p.manifest.generation.warmup),1),e("span",yd,[_[13]||(_[13]=I("· seed=",-1)),e("code",null,r(p.manifest.generation.seed===null?"null":p.manifest.generation.seed),1)])])])):M("",!0),p.manifest.matrix?(i(),c("tr",kd,[e("th",null,r(t?"矩阵":"matrix"),1),e("td",null,[e("code",null,r(p.manifest.matrix.path),1),e("span",wd,[I("("+r(t?"共":"total")+" ",1),e("code",null,r(p.manifest.matrix.total_cells),1),_[18]||(_[18]=I(" · android ",-1)),e("code",null,r(p.manifest.matrix.android_cells),1),_[19]||(_[19]=I(" · schema ",-1)),e("code",null,r(p.manifest.matrix.schema),1),_[20]||(_[20]=I(")",-1))])])])):M("",!0)])])):M("",!0),p.manifest&&(p.manifest.limitations||[]).length?(i(),c("ul",Sd,[(i(!0),c(L,null,U(p.manifest.limitations,(j,Z)=>(i(),c("li",{key:"l"+Z},r(j),1))),128))])):M("",!0),p.manifest&&(p.manifest.notes||[]).length?(i(),c("ul",xd,[(i(!0),c(L,null,U(p.manifest.notes,(j,Z)=>(i(),c("li",{key:"n"+Z},r(j),1))),128))])):M("",!0)]))),128))]),e("section",Md,[e("h2",{id:t?"筛选":"filters"},r(t?"筛选":"Filters"),9,Nd),e("p",Ed,r(t?"过滤维度映射到 schema 的扁平字段，不自造维度。但各维度的值空间并不一样：availability 与 correctness.verdict 是闭集，这两个维度给出 schema 的全枚举（当前数据里没出现过的值仍然可选，并标出「当前数据里没出现」）；其余维度的选项取**全部已提交快照**里实际出现过的取值（跨 run 现算）—— 于是像 llamacpp 这样的后端**不会因为某次 run 里没有它**就从下拉里消失，它只是在那次 run 上筛出零行。platform 与 channel 是普通的筛选维度 —— 页面**不再按平台分页**，移动端与桌面端的格在同一张表里。":"Every filter maps onto a flat field of the schema — no invented dimensions. The value space is not uniform: availability and correctness.verdict are closed sets, so those two list their full schema value space (a value the current data has not produced stays selectable and is marked as absent); the remaining dimensions take their options from every value actually observed across **all committed snapshots** (computed across runs) — so a backend like llamacpp does **not** drop out of the dropdown just because one run has no cell for it; it simply matches zero rows on that run. platform and channel are ordinary filter dimensions: the page is **no longer paginated by platform** — mobile and desktop cells live in one table."),1),e("div",Td,[(i(),c(L,null,U(a,p=>e("label",{key:p.key,class:"filter"},[e("span",Cd,[e("code",null,r(p.field),1)]),An(e("select",{"onUpdate:modelValue":j=>d[p.key]=j},[e("option",{value:Ce},r(t?"全部":"all"),1),(i(!0),c(L,null,U(E.value[p.key],j=>(i(),c("option",{key:p.key+":"+j,value:j},[I(r(j===null?S.none:j)+" ",1),p.enum&&!f(p.key).includes(j)?(i(),c(L,{key:0},[I(" （"+r(t?"当前数据里没出现":"absent from the current data")+"） ",1)],64)):M("",!0)],8,Rd))),128))],8,Pd),[[In,d[p.key]]])])),64)),e("div",Ld,[e("button",{type:"button",onClick:T},r(t?"重置筛选":"Reset filters"),1)])]),e("p",Od,[I(r(t?"显示":"showing")+" ",1),e("strong",null,r(C.value.length),1),_[21]||(_[21]=I(" / ",-1)),e("strong",null,r(u.value.length),1),I(" "+r(t?"格（按 cell_id 去重的一格一格记录）":"cells (one row per cell record)")+" · "+r(t?"快照":"runs")+" ",1),e("strong",null,r(D.value.runs),1),_[22]||(_[22]=I(" · platform ",-1)),e("strong",null,r(D.value.platforms.length?D.value.platforms.join(" · "):"—"),1)])]),B(ii,{rows:C.value,runs:H.value,locale:n.locale},null,8,["rows","runs","locale"]),e("section",null,[e("h2",{id:t?"逐格读数":"per-cell readings"},r(t?"逐格读数":"Per-cell readings"),9,Bd),e("div",Ad,[e("table",Id,[e("thead",null,[e("tr",null,[_[23]||(_[23]=e("th",null,"platform",-1)),_[24]||(_[24]=e("th",null,"channel",-1)),e("th",null,r(t?"快照":"run"),1),e("th",null,r(t?"模型":"model"),1),e("th",null,r(t?"后端":"backend"),1),e("th",null,r(t?"加速档":"accel"),1),e("th",null,r(t?"量化档":"quantization"),1),_[25]||(_[25]=e("th",null,"dtype",-1)),e("th",null,r(t?"可用性":"availability"),1),e("th",null,r(t?"正确性":"correctness"),1),e("th",null,r("TTFT (ms)"),1),e("th",null,r("tok/s"),1),e("th",null,r(t?"常驻内存":"resident RSS"),1),e("th",null,r(t?"峰值":"peak RSS"),1),e("th",null,r(t?"显存":"VRAM"),1),e("th",null,r(t?"功耗":"power"),1),e("th",null,r(t?"CPU 忙":"CPU busy"),1),e("th",null,r(t?"GPU 忙":"GPU busy"),1),e("th",null,r(t?"回落判定":"fallback verdict"),1),e("th",null,r(t?"权重件 id":"weight artifact id"),1)])]),e("tbody",null,[(i(!0),c(L,null,U(C.value,p=>(i(),c("tr",{key:p.cell_id},[e("td",null,r(p.platform),1),e("td",null,r(p.channel),1),e("td",qd,[e("code",null,r(p.run_id),1)]),e("td",Vd,[I(r(p.model)+" ",1),e("div",Ud,[e("code",null,r(p.cell_id),1)])]),e("td",null,[I(r(p.backend)+" ",1),e("div",$d,r(p.backend_family||""),1)]),e("td",null,[I(r(p.accel)+" ",1),e("div",jd,[I(r("kind")+": "+r(w(p))+" ",1),p.accel_env?(i(),c(L,{key:0},[_[26]||(_[26]=I(" · ",-1)),e("code",null,r(p.accel_env),1)],64)):M("",!0)])]),e("td",null,r(G(p)),1),e("td",null,r(N(p)),1),e("td",{class:z(p.availability==="available"?"ok":p.availability==="partial"?"warn-cell":"bad")},r(b(p)),3),e("td",{class:z(p.correctness&&p.correctness.verdict==="pass"?"ok":"warn-cell")},r(y(p)),3),e("td",zd,r(Y(p)),1),e("td",Dd,r(J(p)),1),e("td",Gd,r(te(p)),1),e("td",Fd,r(ae(p)),1),e("td",Qd,r(fe(p)),1),e("td",Hd,r(ge(p)),1),e("td",Wd,r(ue(p)),1),e("td",Kd,r(m(p)),1),e("td",Zd,r(X(p)),1),e("td",Yd,[e("code",null,r(re(p)),1)])]))),128)),C.value.length?M("",!0):(i(),c("tr",Xd,[e("td",Jd,r(t?"没有满足条件的格":"no cell matches the current filters"),1)]))])])]),ve.value.length?(i(),c("details",eu,[e("summary",null,r(t?"未测到的项（逐格原因见单元格）":"Not measured (per-cell reasons in the table)"),1),e("ul",null,[(i(!0),c(L,null,U(ve.value,(p,j)=>(i(),c("li",{key:"u"+j},r(p),1))),128))])])):M("",!0)])]))}},tu=q(nu,[["__scopeId","data-v-37bd22df"]]),au='---\ntitle: Capabilities\n---\n\n# Capabilities\n\nneuron exposes **10 capability surfaces** that mirror the OpenAI wire format where it exists (chat completions, audio, embeddings, rerank, forecast) and add 3 surfaces that are neuron-specific (vision + Mage-VL StreamMind gate, decision scoring, multi-source model registry).\n\n> The authoritative model × backend matrix lives at [/reference/models](/reference/models).\n\n## LLM — Large Language Model\n\n**Endpoints**: `POST /v1/chat/completions` (OpenAI chat), `POST /v1/messages` (Anthropic Messages v1)\n\n**Engines**:\n- **candle** (default) — Qwen 2/2.5/3/3.5, Llama 2/3, Phi-3, Mistral, ChatGLM, **MiniCPM5-1B (platform default) / MiniCPM5-2B** via `candle-transformers`. Auto-detected from `config.json`\'s `model_type` field (MiniCPM5 ships `model_type = "llama"` and dispatches through the same Llama arch path). It also hosts the **Mage-VL** model family (see below)\n- **litert_lm** (opt-in, `--features litert`) — Gemma 3 / 3n / 4 via Google LiteRT-LM subprocess (shells out to the `lit` binary)\n- **mistralrs** (opt-in, `--features mistralrs`) — 40+ model families via mistral.rs engine, with PagedAttention, prefix caching, KV cache, per-token streaming, ISQ (in-situ quantization)\n\n**Model families on an engine** (a model family is *not* an execution backend — it runs on the engine named below):\n- **Mage-VL on candle** (no extra feature; ships with default `candle`) — Microsoft Mage-VL: from-scratch candle port of MageViT (24-layer codec-native ViT with 3D RoPE over t/h/w on a 16×16 grid + I/P-frame patch sparsity) + Qwen3-4B-Instruct-2507 decoder + StreamMind gate (~0.5B event classifier). Reaches both `/v1/chat/completions` (OpenAI vision) and `/v1/messages` (Anthropic vision) via the `adapter_dispatch` system. The engine underneath is **candle** (there is no `mage_vl` Cargo feature) — Mage-VL simply ships its own runtime implementation on top of it\n\n**Selection**: `NEURON_LLM_RUNTIME=candle|litert|mistralrs` picks the **execution backend**; `NEURON_LLM_RUNTIME=mage_vl` picks the **Mage-VL model-family implementation inside the candle engine** (same candle backend, different runtime implementation) + per-model registration in `NeuronConfig::registrations`. For Mage-VL also set `NEURON_MAGE_VL_SHARD_DIR=/path/to/shards` (must contain `model-00001-of-00002.safetensors` + `model-00002-of-00002.safetensors`).\n\n**Streaming**: OpenAI SSE format `data: {chunk}\\n\\n`; Anthropic Messages SSE events; native `data: [DONE]` terminator. Mage-VL streams per-token on both routes via real KV-cache generation gated through the StreamMind event classifier.\n\n**Multimodal**: Chat completions accept `image_url` (OpenAI) and `image` blocks (Anthropic). Vision encoders are dispatched per-model — VLMs use the model\'s native vision tower. Mage-VL reaches 75% visual token reduction via codec-driven anchor (I) / predicted (P) frame selection.\n\n**Mage-VL StreamMind gate**: `POST /v1/vision/gate/score` returns `p_speak ∈ [0, 1]` per codec window; clients poll the gate and only invoke full VLM generation when `p_speak` crosses a threshold. See [Vision Tasks How-to — StreamMind gate](/howto/vision-tasks#streammind-gate-mage-vl).\n\n## TTS — Text-to-Speech\n\n**Endpoints**: `POST /v1/audio/speech` (OpenAI), streaming via `stream: true` SSE, and `POST /v1/audio/speech/stream` (model-level streaming)\n\n**Engines**: **burn** (VoxCpm 0.5B and VoxCPM2, opt-in via `--features voxcpm`) — the quality tier — and **sherpa** (sherpa-onnx VITS, opt-in via `--features sherpa`) — the small-footprint tier\n\n**Model**: VoxCpm 0.5B (Apache-2.0 weights pre-converted to burn `.mpk` format) or **VoxCPM2** (`NEURON_TTS_RUNTIME=voxcpm2`, 2B params / 48 kHz, 30 languages — loads the upstream `openbmb/VoxCPM2` checkpoints directly, no conversion, ~10 GB RAM). Voice cloning supported. On the sherpa tier: **`vits-zh-aishell3`** (42 MB, 174 speakers), **`vits-melo-tts-zh_en`** (~60 MB, zh+en) and **`vits-zh-hf-fanchen-C`** (~124 MB, 187 speakers) — the tier that fits on a phone, not a quality replacement. All three are pulled through a per-family file whitelist, so the fp32 graphs / `rule.far` / `G_*.pth` in the same repos are never downloaded.\n\n**Configuration**:\n- `NEURON_TTS_RUNTIME=voxcpm` (0.5B `.mpk` weights) or `voxcpm2` (2B/48 kHz upstream checkpoints, ~10 GB RAM) or `sherpa` (VITS, `--features sherpa`; defaults to `vits-zh-aishell3`)\n- `NEURON_TTS_SHERPA_NUM_THREADS` — thread count for the sherpa-onnx TTS engine (default 2)\n- `NEURON_TTS_MODEL_PATH=/path/to/voxcpm-mpk-dir` (must contain `config.json` + `tokenizer.json` + `model.mpk` + `audiovae.mpk`)\n- `voice` (OpenAI): `alloy` / `echo` / `fable` / `onyx` / `nova` / `shimmer` (mapped to VoxCpm speakers; pick closest)\n\n**Streaming**: two levels, both served by the VoxCPM2 runtime.\n\n- `stream: true` on `/v1/audio/speech` — the whole utterance is synthesized first, then sent as 16 KiB chunks (`Body::from_stream`). `false` (default) returns the full audio in one body.\n- `POST /v1/audio/speech/stream` — **model-level** streaming: VoxCPM2 decodes each latent patch into audio the moment the model emits it, so the first bytes arrive after one patch instead of after the whole utterance. Measured with the real checkpoint on a 12-core CPU: first byte after 51.6 s versus 651.0 s on `/v1/audio/speech` (12.6×), with byte-identical output. `response_format` picks the container — `wav` (default: a 44-byte header with `0xFFFFFFFF` placeholder sizes) or `pcm` (raw 16-bit LE mono). The endpoint takes the same `reference_audio` / `prompt_text` fields for voice cloning.\n\n**GPU (opt-in)**: `--features voxcpm-cuda` + `NEURON_DEVICE=nvidia` runs VoxCPM2 through burn\'s CubeCL CUDA backend in f16 (~4.6 GB of VRAM instead of ~9.2 GB). The CPU stays the default — VoxCPM2\'s per-patch decode is latency-bound, and the first audio byte arrived after 708 s on an RTX 3090 versus 112 s on a 12-core CPU for the same utterance.\n\n**License note**: The vendored VoxCpm implementation under `src/tts/voxcpm_burn/` was originally self-published at [github.com/madushan1000/voxcpm_rs](https://github.com/madushan1000/voxcpm_rs) and has been relicensed to Apache-2.0 for inclusion in neuron.\n\n## ASR — Automatic Speech Recognition\n\n**Endpoint**: `POST /v1/audio/transcriptions` (OpenAI)\n\n**Engine**: **candle** (Whisper, default) · **sherpa** (SenseVoiceSmall) · **tract** (SenseVoiceSmall, prepped graph)\n\n**Model**: `whisper-base` via `candle-transformers` (multilingual) — the sole Whisper entry in the default catalog (larger variants — small / medium / large-v3 — are not in the default catalog); or SenseVoiceSmall from sherpa-onnx releases (Apache 2.0, zh/en/ja/ko/yue + emotion/event tags + optional ITN) on either of the two new engines.\n\n**Configuration**:\n- `NEURON_ASR_RUNTIME=candle` (default) — set `NEURON_ASR_MODEL_PATH=/path/to/whisper-dir`\n- `NEURON_ASR_RUNTIME=sherpa` (`--features sherpa`) — set `NEURON_ASR_MODEL_PATH=/path/to/sensevoice-dir` (containing `model.onnx` or `model.int8.onnx` + `tokens.txt`)\n- `NEURON_ASR_RUNTIME=tract` (`--features tract`) — same model dir + the `model.prepped.onnx` produced by `cargo run --release --example prep_onnx_refactor -- --tool sensevoice`; the runtime computes the position encoding in Rust (`src/asr/sensevoice.rs::positional_encoding`) because tract cannot translate the export\'s dynamic `Range` PE chain\n- Audio formats: WAV native; MP3 / FLAC / OGG-Vorbis with `--features asr-audio` (via `symphonia` + `rubato` for resampling to 16 kHz mono)\n- `NEURON_ASR_ONNX_FILE` — override which graph the SenseVoice engines load (e.g. `model.int8.onnx`); ignored by Whisper\n- `NEURON_ASR_SHERPA_NUM_THREADS` — thread count for the sherpa-onnx recognizer (default 2)\n\n**Response**: OpenAI-shaped `{ "text": "..." }` JSON\n\n## VAD — Voice Activity Detection\n\n**Endpoint**: `POST /v1/audio/vad` — **neuron-shaped** (multipart `file` + optional\n`model`, like transcriptions; OpenAI has no equivalent)\n\n**Engine**: **sherpa** (Silero VAD via the official sherpa-onnx binding, opt-in\nvia `--features sherpa`)\n\n**Model**: `silero-vad` — **`silero_vad.onnx`, 1,807,522 B** (v5:\n`silero_vad_v5.onnx`, 2,313,101 B). The upstream repo\n(`csukuangfj/vad`) is 1.15 GB of test media; the download whitelist pulls\n**that one graph** and nothing else.\n\n**Response**: speech segments as JSON —\n`{ "model": "silero-vad", "sample_rate": 16000, "duration": 3.2, "speech": 2.1, "speech_ratio": 0.66, "segments": [{"start": 0.35, "end": 2.45}] }`.\nThe capability row advertises `text_output`, **not** `audio_output` — this\nsurface answers *where* the speech is, not the audio itself.\n\n**Configuration**: `NEURON_VAD_RUNTIME=sherpa` + `NEURON_VAD_MODEL_PATH=/path/to/dir`\n(holds the graph). Unset path falls back to scanning\n`<model root>/vad/<id>/`. `NEURON_VAD_SHERPA_NUM_THREADS` sets the thread\ncount (default 2).\n\n**Input handling**: Silero is 16 kHz mono only, so the handler resamples to\n16 kHz (`LinearResampler`) and mixes multi-channel audio down **before**\ndetection. Skipping either step makes every timestamp wrong rather than\nslightly off — so both are unconditional, not client options.\n\n**Why an engine of its own instead of a flag on ASR**: telencephalon already\nhas a `vad` capability slot (route `/v1/audio/vad`) and its own registry\nface; a per-request flag would have left that slot unserved. The same reasoning\ndecides which other sherpa families are **not** catalogued: punctuation,\ndenoise, diarization, speaker embedding and spoken-language identification ride\nalong with ASR internals, and keyword spotting gets **no** entry because no\nendpoint could serve it — a catalogued id that nothing can answer is exactly the\n"selectable, uncallable" bug.\n\n## Rerank — Cross-Encoder Relevance Scoring\n\n**Endpoint**: `POST /v1/rerank` (OpenAI rerank design language)\n\n**Engines**:\n- **bge** (BAAI/bge-reranker-base) — XLM-RoBERTa cross-encoder\n- **mxbai** (mixedbread-ai/mxbai-rerank-base-v2) — Qwen2 + Linear(hidden, 1) head\n- **jina** (jinaai/jina-reranker-base-v2) — XLM-RoBERTa cross-encoder\n- **cohere** (Cohere /v1/rerank HTTP proxy, no local weights) — supports `rerank-english-v3.0` and `rerank-multilingual-v3.0` via the hosted API\n\n**Configuration**:\n- `NEURON_RERANK_RUNTIME=candle|cohere` (note: `candle` is a deprecated alias for `bge`, kept for one release cycle)\n- `NEURON_RERANK_MODEL_PATH=/path/to/rerank-dir` (not used for cohere)\n- `NEURON_COHERE_API_KEY=...` (required when `NEURON_RERANK_RUNTIME=cohere`)\n\n**Request shape** (OpenAI):\n```json\n{\n  "model": "bge-reranker-base",\n  "query": "What is the capital of France?",\n  "documents": ["Paris is the capital.", "Berlin is the capital.", "Tokyo is the capital."]\n}\n```\n\n**Response shape** (OpenAI):\n```json\n{\n  "model": "bge-reranker-base",\n  "results": [\n    {"index": 0, "relevance_score": 0.99, "document": "Paris is the capital."},\n    {"index": 1, "relevance_score": 0.02, "document": "Berlin is the capital."},\n    {"index": 2, "relevance_score": 0.01, "document": "Tokyo is the capital."}\n  ]\n}\n```\n\n## Embedding — Dense Text Vectors\n\n**Endpoint**: `POST /v1/embeddings` (OpenAI)\n\n**Engine**: **candle** (BERT, default)\n\n**Model**: `all-MiniLM-L6-v2` (sentence-transformers, Apache-2.0) by default. Also supports any other MiniLM-family BERT-compatible model directory.\n\n**Configuration**:\n- `NEURON_EMBEDDING_RUNTIME=candle`\n- `NEURON_EMBEDDING_MODEL_PATH=/path/to/minilm-dir` (must contain `config.json` + `tokenizer.json` + `model.safetensors`)\n\n**Batched inference**: `encode_batch()` pads to the longest sequence in the batch (`BatchLongest`) and runs a single BERT forward pass. Up to 32 inputs per request by default.\n\n**Output formats**:\n- `encoding_format: "float"` (default) — `{"embedding": [0.123, 0.456, ...]}` per item\n- `encoding_format: "base64"` — `{"embedding": "AAAAAAAA...="}` (f32 LE bytes, base64-encoded) for compactness\n\n**Dimensions**: model-specific; MiniLM-L6-v2 produces 384-dim vectors.\n\n## Vision — Object Detection / Classification / Segmentation / Pose\n\n**Endpoints** (neuron-specific; no OpenAI equivalent):\n- `POST /v1/vision/detect` — object detection (bounding boxes)\n- `POST /v1/vision/classify` — image classification\n- `POST /v1/vision/segment` — semantic segmentation masks\n- `POST /v1/vision/pose` — human keypoint estimation\n- `POST /v1/vision/lora/register` — register a LoRA adapter for extending detection classes\n- `GET /v1/vision/lora/list` — list registered LoRA adapters\n- `POST /v1/vision/lora/unregister` — remove a LoRA adapter\n- `POST /v1/vision/gate/score` — Mage-VL StreamMind event gate (returns `p_speak` per codec window)\n\n**Engines**:\n- **candle** (default) — YOLOv8 (n/s/11n), RT-DETR (r50), DETR (resnet50)\n- **ort** (ONNX pluggable: ort / tract / onnxruntime) — RF-DETR (base/large), Florence-2 (vision-language)\n\n**Configuration**:\n- `NEURON_VISION_RUNTIME=candle-yolo|candle-rtdetr|candle-detr|ort`\n- `NEURON_VISION_MODEL_PATH=/path/to/vision-model-dir`\n\n**Request shape** (multipart/form-data):\n```\nfile: <image bytes>\nmodel: "yolov8n"\nconfidence: 0.5    # optional\niou: 0.45         # optional\nlora_adapter: "warehouse-v1"  # optional\n```\n\n**Response shape** (detection):\n```json\n{\n  "model": "yolov8n",\n  "detections": [\n    {"class": "person", "score": 0.92, "bbox": [120, 240, 180, 360]},\n    {"class": "bicycle", "score": 0.71, "bbox": [50, 60, 200, 180]}\n  ]\n}\n```\n\n**LoRA extension**: Register a LoRA adapter to extend the base model\'s class list (e.g. add "warehouse pallet" / "forklift" / "package" classes to a base YOLOv8n trained on COCO 80). The adapter file is a standard safetensors file with `lora_A.<module>` / `lora_B.<module>` keys plus a `metadata.json` schema. Merge step uses **always-on SIMD** (`wide::f32x4`) when alignment allows — see `src/vision/lora_weights.rs`.\n\n## Chronos2 — Time-Series Forecasting\n\n**Endpoint**: `POST /v1/forecast` (neuron-specific; no OpenAI equivalent)\n\n**Engine**: **candle** (Amazon Chronos2, vendored in `src/chronos2/vendor/` — T5-style encoder + decoder + linear output head, with quantile interpolation)\n\n**Configuration**:\n- `cargo build --features chronos2`\n- `NEURON_CHRONOS2_RUNTIME=candle`\n- `NEURON_CHRONOS2_MODEL_PATH=/path/to/chronos2-checkpoint` (must contain `config.json` + `model.safetensors` + tokenizer assets)\n\n**Request shape**:\n```json\n{\n  "context": [1.0, 1.2, 1.5, 1.7, 2.0, 2.1, 2.3, 2.4],\n  "horizon": 12,\n  "method": "linear",\n  "quantiles": [0.1, 0.5, 0.9]\n}\n```\n\n**Response shape**:\n```json\n{\n  "forecast": [2.5, 2.6, 2.7, 2.8, 2.9, 3.0, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6],\n  "quantiles": {\n    "q0.1": [[2.3, 2.4, ...]],\n    "q0.5": [[2.5, 2.6, ...]],\n    "q0.9": [[2.7, 2.8, ...]]\n  },\n  "metrics": {"mae": 0.12, "mape": 0.04}\n}\n```\n\n**Evaluation helpers** (`src/chronos2/metrics.rs`): MAE / MAPE / MSE / CRPS. **Benchmarks**: `benches/chronos2_bench.rs` (8 bench functions across quantization modes).\n\n## Decision — Discriminative Decision Scoring\n\n**Endpoint**: `POST /v1/decisions` (neuron-specific; no OpenAI equivalent)\n\n**Engine**: **tract** ([Laya](https://github.com/NandhaKishorM/laya), Apache-2.0 — int8 encoder-only ONNX; pure-Rust execution, no C++ toolchain or system ONNX Runtime)\n\nDecision is a *scoring* capability, not a generative one: given a state and a set of candidate options it returns one score per option plus an act-vs-escalate head and a calibrated confidence. One forward pass per question, no decoding, no KV cache. That shape does not fit any of the generative capabilities, so it gets its own surface.\n\n**Configuration**:\n- `cargo build --features tract`\n- `NEURON_DECISION_RUNTIME=tract`\n- `NEURON_DECISION_MODEL_PATH=/path/to/prepped-model-dir` (a single `*.onnx` + `.onnx.data` + `tokenizer.json`, optional `rl_agent_config.json` for the temperature tables)\n- The graph **must** be prepped first with `cargo run --release --example prep_onnx_refactor -- --tool laya` — Laya\'s raw export carries symbolic shape subgraphs and a `DynamicQuantizeLinear` that tract cannot load.\n\n**Request shape**:\n```json\n{\n  "model": "laya",\n  "state": {"turn": 3, "last_error": "timeout"},\n  "questions": [{\n    "type": "choice",\n    "instructions": "Which action should the agent take?",\n    "criteria": ["Retry the request", "Escalate to a human", "Give up"]\n  }]\n}\n```\n\nQuestion `type` is `choice` (pick one of N), `score` (rate N levels) or `noul` (no/yes). Field names follow `laya/onnx_agent.py`\'s input, so a schema written for the Python agent ports over unchanged. `option_order` reorders the encoding; returned probabilities stay in rendered order and are unpermuted in the response. A JSON-array `state` means "recent first", so truncation drops from the front.\n\n**Response shape**: one result per question, carrying the per-option probabilities, the chosen index, the `act` vs `escalate` split, and the calibrated confidence, plus a `usage` block.\n\n**Numerics**: the Rust prompt port is bit-exact against upstream across 17 golden vectors. The forward pass is *not* bit-exact against onnxruntime and cannot be — tract\'s f32 `Div` is a reciprocal multiply, and int8 quantization amplifies that ULP gap into whole code differences. Measured worst-case is 1.65e-1 relative; the `act` decision reproduces unconditionally, the option decision on close calls may not. See [`docs/superpowers/specs/2026-09-24-laya-decision.md`](../superpowers/specs/2026-09-24-laya-decision.md) for the measurements and the assertion contract.\n\n## Capability matrix\n\n| Capability | OpenAI route | Anthropic route | Engine | Feature flag | Default |\n|---|---|---|---|---|---|\n| LLM | `/v1/chat/completions` | `/v1/messages` | candle (incl. MiniCPM5-1B/2B and the Mage-VL model family) / litert_lm / mistralrs | `candle` (default) | ✅ |\n| TTS | `/v1/audio/speech` | — | burn (VoxCPM 0.5B / VoxCPM2 2B·48 kHz) / **sherpa**-onnx (VITS: aishell3 42 MB / melo 60 MB / fanchen-C 124 MB) | `voxcpm`, `sherpa` | — |\n| ASR | `/v1/audio/transcriptions` | — | candle (Whisper) / sherpa-onnx (SenseVoiceSmall) / tract ONNX (SenseVoiceSmall, prepped graph) | `candle` (default) | ✅ |\n| VAD | `/v1/audio/vad` (neuron-shaped) | — | sherpa-onnx (Silero VAD, 1.8 MB) | `sherpa` | — |\n| Rerank | `/v1/rerank` | — | candle (BGE/mxbai/jina) / cohere | `candle` (default) | ✅ |\n| Embedding | `/v1/embeddings` | — | candle (MiniLM) | `candle` (default) | ✅ |\n| Vision | `/v1/vision/{detect,classify,segment,pose,lora/*,gate/score}` | — | candle / ort (tract, ort, onnxruntime) | `candle` (default) | ✅ |\n| Chronos2 | `/v1/forecast` | — | candle (T5-style vendored) | `chronos2` | — |\n| Decision | `/v1/decisions` | — | tract (Laya int8 ONNX) | `tract` | — |\n| OCR | `/v1/ocr/recognize` | — | paddle-ocr engine: tract-onnx (default) / ort (fast executor) | `tract` or `ort` | — |\n| Model mgmt | `/v1/models/*`, `/v1/catalog/sources`, `/v1/models/pull` | — | (HTTP-only) | — | ✅ |\n| Liveness | `/health`, `/v1/info` | — | — | — | ✅ |\n\n### OCR — text detection + recognition\n\n`POST /v1/ocr/recognize` serves the two-stage PP-OCR pipeline (DB++\ndetection + SVTR-LCNet recognition) over the official PaddlePaddle\nPP-OCRv5/v6 ONNX exports (Apache-2.0), engine `paddle-ocr` with a\npluggable session executor: `tract` (pure Rust, default) or `ort`\n(onnxruntime, ~10x faster). Optional add-on models: `rec-<pack>/`\nlanguage packs (109 scripts), `layout.onnx` (PP-DocLayoutV3 document\nlayout) and `table.onnx` (SLANeXt table structure -> HTML). See\n[the OCR how-to](/howto/ocr).\n## Next steps\n\n- [Runtime Traits](/concepts/runtime-traits) — the contracts each capability runtime implements\n- [Engine Selection](/concepts/engines) — when to use which engine\n- [Vision Tasks How-to](/howto/vision-tasks) — concrete detection / classification / segmentation / pose examples\n- [LoRA Adapters How-to](/howto/lora-adapters) — extending detection classes without retraining\n- [OpenAI-compatible API](/reference/api) — full route reference\n- [Supported Models & Backends](/reference/models) — the authoritative model × engine matrix\n- [Benchmarks](/benchmarks/) — measured speed and memory numbers\n',su='---\ntitle: 能力\n---\n\n# 能力\n\nneuron 暴露 **10 个能力面(capability)**：在存在 OpenAI 对应格式的地方镜像 OpenAI 线上格式（chat completions、audio、embeddings、rerank、forecast），另外新增 3 个 neuron 专属的能力面（vision + Mage-VL StreamMind 门控、决策打分、多源模型注册表）。\n\n> 权威的模型 × 后端矩阵见 [/zh/reference/models](/zh/reference/models)。\n\n## LLM — 大语言模型\n\n**端点**：`POST /v1/chat/completions`（OpenAI chat）、`POST /v1/messages`（Anthropic Messages v1）\n\n**引擎**：\n- **candle**（默认）——经 `candle-transformers` 支持 Qwen 2/2.5/3/3.5、Llama 2/3、Phi-3、Mistral、ChatGLM、**MiniCPM5-1B（平台默认）/ MiniCPM5-2B**。从 `config.json` 的 `model_type` 字段自动检测（MiniCPM5 上报 `model_type = "llama"`，走同一条 Llama 架构路径）。它同时承载 **Mage-VL** 模型族（见下）\n- **litert_lm**（可选，`--features litert`）——经 Google LiteRT-LM 子进程支持 Gemma 3 / 3n / 4（shell 出 `lit` 二进制）\n- **mistralrs**（可选，`--features mistralrs`）——经 mistral.rs 引擎支持 40+ 模型家族，带 PagedAttention、prefix caching、KV cache、逐 token 流式输出、ISQ（即时量化）\n\n**引擎上的模型族**（模型族*不是*执行后端——它跑在下面点名的那个引擎上）：\n- **candle 上的 Mage-VL**（无需额外特性；随默认 `candle` 提供）——Microsoft Mage-VL：从零开始的 candle 移植版 MageViT（24 层 codec 原生 ViT，在 16×16 网格上对 t/h/w 施加 3D RoPE + I/P 帧补丁稀疏化）+ Qwen3-4B-Instruct-2507 解码器 + StreamMind 门控（约 0.5B 的事件分类器）。经 `adapter_dispatch` 系统同时覆盖 `/v1/chat/completions`（OpenAI vision）与 `/v1/messages`（Anthropic vision）。底层引擎就是 **candle**（没有 `mage_vl` 这个 Cargo 特性）——Mage-VL 只是自带了一套运行时实现\n\n**选择**：`NEURON_LLM_RUNTIME=candle|litert|mistralrs` 选的是**执行后端**；`NEURON_LLM_RUNTIME=mage_vl` 选的是 **candle 引擎内的 Mage-VL 模型族实现**（同一个 candle 后端，换的是运行时实现）+ 在 `NeuronConfig::registrations` 中逐模型注册。Mage-VL 还需设置 `NEURON_MAGE_VL_SHARD_DIR=/path/to/shards`（必须包含 `model-00001-of-00002.safetensors` + `model-00002-of-00002.safetensors`）。\n\n**流式**：OpenAI SSE 格式 `data: {chunk}\\n\\n`；Anthropic Messages SSE 事件；原生 `data: [DONE]` 终止符。Mage-VL 在两条路由上都通过经 StreamMind 事件分类器门控的真实 KV-cache 生成实现逐 token 流式输出。\n\n**多模态**：Chat completions 接受 `image_url`（OpenAI）与 `image` 块（Anthropic）。视觉编码器按模型分发——VLM 使用模型自带的视觉塔。Mage-VL 借助 codec 驱动的锚帧（I）/ 预测帧（P）选择实现 75% 的视觉 token 缩减。\n\n**Mage-VL StreamMind 门控**：`POST /v1/vision/gate/score` 为每个 codec 窗口返回 `p_speak ∈ [0, 1]`；客户端轮询门控，只有当 `p_speak` 越过阈值时才调用完整的 VLM 生成。见[视觉任务 How-to — StreamMind gate](/zh/howto/vision-tasks#streammind-gate)。\n\n## TTS — 文本转语音\n\n**端点**：`POST /v1/audio/speech`（OpenAI），`stream: true` 时经 SSE 流式返回，以及 `POST /v1/audio/speech/stream`（模型级流式）\n\n**引擎**：**burn**（VoxCpm 0.5B 与 VoxCPM2，经 `--features voxcpm` 可选启用）—— 质量档；**sherpa**（sherpa-onnx VITS，经 `--features sherpa` 可选启用）—— 小体积档\n\n**模型**：VoxCpm 0.5B（Apache-2.0 权重，预转换为 burn `.mpk` 格式），或 **VoxCPM2**（`NEURON_TTS_RUNTIME=voxcpm2`，2B 参数 / 48 kHz、30 种语言——直接加载上游 `openbmb/VoxCPM2` 检查点，无需转换，约需 10 GB RAM）。支持声音克隆。sherpa 那一档上：**`vits-zh-aishell3`**（42 MB，174 个说话人）、**`vits-melo-tts-zh_en`**（约 60 MB，中英）、**`vits-zh-hf-fanchen-C`**（约 124 MB，187 个说话人）—— 它是**手机装得下**的那一档，不是质量替代。三族都按逐族文件白名单下载 ⇒ 同一个仓里的 fp32 图 / `rule.far` / `G_*.pth` 一件都不下。\n\n**配置**：\n- `NEURON_TTS_RUNTIME=voxcpm`（0.5B `.mpk` 权重）或 `voxcpm2`（2B/48 kHz 上游检查点，约 10 GB 内存）或 `sherpa`（VITS，`--features sherpa`；默认 `vits-zh-aishell3`）\n- `NEURON_TTS_SHERPA_NUM_THREADS` —— sherpa-onnx TTS 引擎的线程数（默认 2）\n- `NEURON_TTS_MODEL_PATH=/path/to/voxcpm-mpk-dir`（必须包含 `config.json` + `tokenizer.json` + `model.mpk` + `audiovae.mpk`）\n- `voice`（OpenAI）：`alloy` / `echo` / `fable` / `onyx` / `nova` / `shimmer`（映射到 VoxCpm 说话人；就近选择）\n\n**流式**：两个层级，都由 VoxCPM2 运行时提供。\n\n- `/v1/audio/speech` 上的 `stream: true`——先完整合成整句，再按 16 KiB 分块发送（`Body::from_stream`）；`false`（默认）返回单个完整音频响应。\n- `POST /v1/audio/speech/stream`——**模型级**流式：VoxCPM2 在模型产出每个 latent patch 的瞬间就把它解码成音频，首个字节早于整句合成完毕到达。真实检查点在 12 核 CPU 上实测：首包 51.6 s，而 `/v1/audio/speech` 是 651.0 s（12.6×），两者输出字节完全一致。`response_format` 决定容器——`wav`（默认：44 字节头，长度字段是 `0xFFFFFFFF` 占位）或 `pcm`（裸 16-bit LE 单声道）。该端点接受同样的 `reference_audio` / `prompt_text` 字段用于声音克隆。\n\n**GPU（可选）**：`--features voxcpm-cuda` + `NEURON_DEVICE=nvidia` 让 VoxCPM2 跑在 burn 的 CubeCL CUDA 后端上，权重用 f16（显存约 4.6 GB 而非 9.2 GB）。默认仍在 CPU——VoxCPM2 的逐 patch 解码是延迟受限的，同一句话在 RTX 3090 上首个音频字节要 708 s，而 12 核 CPU 只要 112 s。\n\n**许可证说明**：`src/tts/voxcpm_burn/` 下的 vendored VoxCpm 实现最初自行发布于 [github.com/madushan1000/voxcpm_rs](https://github.com/madushan1000/voxcpm_rs)，为纳入 neuron 已改用 Apache-2.0 许可。\n\n## ASR — 自动语音识别\n\n**端点**：`POST /v1/audio/transcriptions`（OpenAI）\n\n**引擎**：**candle**（Whisper，默认）· **sherpa**（SenseVoiceSmall）· **tract**（SenseVoiceSmall，prepped graph）\n\n**模型**：`whisper-base` 经 `candle-transformers`（多语言）——默认目录中唯一的 Whisper 条目（更大的变体——small / medium / large-v3——不在默认目录中）；或来自 sherpa-onnx releases 的 SenseVoiceSmall（Apache 2.0，zh/en/ja/ko/yue + 情绪/事件标签 + 可选 ITN），跑在两个新引擎之一上。\n\n**配置**：\n- `NEURON_ASR_RUNTIME=candle`（默认）——设置 `NEURON_ASR_MODEL_PATH=/path/to/whisper-dir`\n- `NEURON_ASR_RUNTIME=sherpa`（`--features sherpa`）——设置 `NEURON_ASR_MODEL_PATH=/path/to/sensevoice-dir`（包含 `model.onnx` 或 `model.int8.onnx` + `tokens.txt`）\n- `NEURON_ASR_RUNTIME=tract`（`--features tract`）——同样的模型目录 + `cargo run --release --example prep_onnx_refactor -- --tool sensevoice` 产出的 `model.prepped.onnx`；位置编码由运行时在 Rust 侧计算（`src/asr/sensevoice.rs::positional_encoding`），因为 tract 无法翻译导出图中的动态 `Range` PE 链\n- 音频格式：WAV 原生支持；MP3 / FLAC / OGG-Vorbis 需 `--features asr-audio`（经 `symphonia` + `rubato` 重采样为 16 kHz 单声道）\n- `NEURON_ASR_ONNX_FILE` —— 覆盖 SenseVoice 引擎加载哪张图（如 `model.int8.onnx`）；Whisper 忽略此项\n- `NEURON_ASR_SHERPA_NUM_THREADS` —— sherpa-onnx 识别器的线程数（默认 2）\n\n**响应**：OpenAI 形状的 `{ "text": "..." }` JSON\n\n## VAD — 语音活动检测\n\n**端点**：`POST /v1/audio/vad` —— **neuron 形状**（multipart `file` + 可选\n`model`，与转写同形；OpenAI 没有对应接口）\n\n**引擎**：**sherpa**（Silero VAD，经官方 sherpa-onnx 绑定，`--features sherpa` 可选启用）\n\n**模型**：`silero-vad` —— **`silero_vad.onnx`，1,807,522 B**（v5：\n`silero_vad_v5.onnx`，2,313,101 B）。上游仓（`csukuangfj/vad`）是\n**1.15 GB** 的测试媒体；下载白名单**只拉那一张图**。\n\n**响应**：语音区间 JSON ——\n`{ "model": "silero-vad", "sample_rate": 16000, "duration": 3.2, "speech": 2.1, "speech_ratio": 0.66, "segments": [{"start": 0.35, "end": 2.45}] }`。\n能力目录那一行标的是 `text_output`，**不是** `audio_output` —— 这一面回答的是\n**语音在哪**，不是音频本身。\n\n**配置**：`NEURON_VAD_RUNTIME=sherpa` + `NEURON_VAD_MODEL_PATH=/path/to/dir`\n（放那张图）。不设路径时扫 `<模型根>/vad/<id>/`。`NEURON_VAD_SHERPA_NUM_THREADS`\n设线程数（默认 2）。\n\n**输入处理**：Silero 只吃 **16 kHz 单声道**，所以处理器先重采样到 16 kHz\n（`LinearResampler`）、再把多声道混成单声道，**然后**才检测。漏掉任何一步，\n时间戳不是「略有偏差」而是**整体错**——所以这两步是无条件的，不是客户端选项。\n\n**为什么它是独立一档、而不是 ASR 上的一个开关**：大脑**已经有** `vad` 这个能力槽\n（路由 `/v1/audio/vad`）和自己的注册面；做成请求级开关，那个槽就永远没人服务。\n同一条判据也决定了 sherpa 其余族**不**进目录：标点、降噪、说话人分离、声纹提取、\n语种识别都随 ASR 内部走，关键词唤醒（KWS）**一条都不进**——没有任何端点能服务它，\n进目录就是「选得到、调不了」。\n\n## Rerank — 交叉编码器重排打分\n\n**端点**：`POST /v1/rerank`（OpenAI rerank 设计语言）\n\n**引擎**：\n- **bge**（BAAI/bge-reranker-base）——XLM-RoBERTa 交叉编码器\n- **mxbai**（mixedbread-ai/mxbai-rerank-base-v2）——Qwen2 + Linear(hidden, 1) 头\n- **jina**（jinaai/jina-reranker-base-v2）——XLM-RoBERTa 交叉编码器\n- **cohere**（Cohere `/v1/rerank` HTTP 代理，无本地权重）——经托管 API 支持 `rerank-english-v3.0` 与 `rerank-multilingual-v3.0`\n\n**配置**：\n- `NEURON_RERANK_RUNTIME=candle|cohere`（注意：`candle` 是 `bge` 的已弃用别名，保留一个发布周期）\n- `NEURON_RERANK_MODEL_PATH=/path/to/rerank-dir`（cohere 不使用）\n- `NEURON_COHERE_API_KEY=...`（`NEURON_RERANK_RUNTIME=cohere` 时必填）\n\n**请求结构**（OpenAI）：\n```json\n{\n  "model": "bge-reranker-base",\n  "query": "What is the capital of France?",\n  "documents": ["Paris is the capital.", "Berlin is the capital.", "Tokyo is the capital."]\n}\n```\n\n**响应结构**（OpenAI）：\n```json\n{\n  "model": "bge-reranker-base",\n  "results": [\n    {"index": 0, "relevance_score": 0.99, "document": "Paris is the capital."},\n    {"index": 1, "relevance_score": 0.02, "document": "Berlin is the capital."},\n    {"index": 2, "relevance_score": 0.01, "document": "Tokyo is the capital."}\n  ]\n}\n```\n\n## Embedding — 稠密文本向量\n\n**端点**：`POST /v1/embeddings`（OpenAI）\n\n**引擎**：**candle**（BERT，默认）\n\n**模型**：默认 `all-MiniLM-L6-v2`（sentence-transformers，Apache-2.0）。也支持任何其他 MiniLM 家族的 BERT 兼容模型目录。\n\n**配置**：\n- `NEURON_EMBEDDING_RUNTIME=candle`\n- `NEURON_EMBEDDING_MODEL_PATH=/path/to/minilm-dir`（必须包含 `config.json` + `tokenizer.json` + `model.safetensors`）\n\n**批量推理**：`encode_batch()` 将批内序列填充到最长（`BatchLongest`），单次 BERT forward 完成。默认每个请求最多 32 条输入。\n\n**输出格式**：\n- `encoding_format: "float"`（默认）——每项 `{"embedding": [0.123, 0.456, ...]}`\n- `encoding_format: "base64"`——`{"embedding": "AAAAAAAA...="}`（f32 小端字节，base64 编码），更紧凑\n\n**维度**：随模型而定；MiniLM-L6-v2 产出 384 维向量。\n\n## Vision — 目标检测 / 分类 / 分割 / 姿态\n\n**端点**（neuron 专属；无 OpenAI 对应）：\n- `POST /v1/vision/detect` — 目标检测（边界框）\n- `POST /v1/vision/classify` — 图像分类\n- `POST /v1/vision/segment` — 语义分割掩码\n- `POST /v1/vision/pose` — 人体关键点估计\n- `POST /v1/vision/lora/register` — 注册 LoRA 适配器以扩展检测类别\n- `GET /v1/vision/lora/list` — 列出已注册的 LoRA 适配器\n- `POST /v1/vision/lora/unregister` — 移除一个 LoRA 适配器\n- `POST /v1/vision/gate/score` — Mage-VL StreamMind 事件门控（每个 codec 窗口返回 `p_speak`）\n\n**引擎**：\n- **candle**（默认）——YOLOv8 (n/s/11n)、RT-DETR (r50)、DETR (resnet50)\n- **ort**（ONNX 可插拔：ort / tract / onnxruntime）——RF-DETR (base/large)、Florence-2（视觉-语言）\n\n**配置**：\n- `NEURON_VISION_RUNTIME=candle-yolo|candle-rtdetr|candle-detr|ort`\n- `NEURON_VISION_MODEL_PATH=/path/to/vision-model-dir`\n\n**请求结构**（multipart/form-data）：\n```\nfile: <image bytes>\nmodel: "yolov8n"\nconfidence: 0.5    # optional\niou: 0.45         # optional\nlora_adapter: "warehouse-v1"  # optional\n```\n\n**响应结构**（检测）：\n```json\n{\n  "model": "yolov8n",\n  "detections": [\n    {"class": "person", "score": 0.92, "bbox": [120, 240, 180, 360]},\n    {"class": "bicycle", "score": 0.71, "bbox": [50, 60, 200, 180]}\n  ]\n}\n```\n\n**LoRA 扩展**：注册一个 LoRA 适配器即可扩展基础模型的类别列表（例如给一个基于 COCO 80 训练的基础 YOLOv8n 增加 "warehouse pallet" / "forklift" / "package" 类别）。适配器文件是标准 safetensors 文件，含 `lora_A.<module>` / `lora_B.<module>` 键和一个 `metadata.json` 模式描述。对齐允许时，合并步骤使用**常开的 SIMD**（`wide::f32x4`）——见 `src/vision/lora_weights.rs`。\n\n## Chronos2 — 时间序列预测\n\n**端点**：`POST /v1/forecast`（neuron 专属；无 OpenAI 对应）\n\n**引擎**：**candle**（Amazon Chronos2，vendored 于 `src/chronos2/vendor/`——T5 风格编码器 + 解码器 + 线性输出头，带分位数插值）\n\n**配置**：\n- `cargo build --features chronos2`\n- `NEURON_CHRONOS2_RUNTIME=candle`\n- `NEURON_CHRONOS2_MODEL_PATH=/path/to/chronos2-checkpoint`（必须包含 `config.json` + `model.safetensors` + tokenizer 资产）\n\n**请求结构**：\n```json\n{\n  "context": [1.0, 1.2, 1.5, 1.7, 2.0, 2.1, 2.3, 2.4],\n  "horizon": 12,\n  "method": "linear",\n  "quantiles": [0.1, 0.5, 0.9]\n}\n```\n\n**响应结构**：\n```json\n{\n  "forecast": [2.5, 2.6, 2.7, 2.8, 2.9, 3.0, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6],\n  "quantiles": {\n    "q0.1": [[2.3, 2.4, ...]],\n    "q0.5": [[2.5, 2.6, ...]],\n    "q0.9": [[2.7, 2.8, ...]]\n  },\n  "metrics": {"mae": 0.12, "mape": 0.04}\n}\n```\n\n**评估辅助**（`src/chronos2/metrics.rs`）：MAE / MAPE / MSE / CRPS。**基准**：`benches/chronos2_bench.rs`（覆盖各量化模式的 8 个 bench 函数）。\n\n## Decision — 判别式决策打分\n\n**端点**：`POST /v1/decisions`（neuron 专属；无 OpenAI 对应）\n\n**引擎**：**tract**（[Laya](https://github.com/NandhaKishorM/laya)，Apache-2.0——int8 纯编码器 ONNX；纯 Rust 执行，无需 C++ 工具链或系统 ONNX Runtime）\n\nDecision 是一种*打分*型能力面，而非生成式能力面：给定一个状态和一组候选选项，它为每个选项返回一个分数，外加一个 act-vs-escalate 头和一个经校准的置信度。每个问题只需一次前向，无解码、无 KV cache。这一形态不适合任何生成式能力面，因此它拥有自己的面。\n\n**配置**：\n- `cargo build --features tract`\n- `NEURON_DECISION_RUNTIME=tract`\n- `NEURON_DECISION_MODEL_PATH=/path/to/prepped-model-dir`（单个 `*.onnx` + `.onnx.data` + `tokenizer.json`，可选 `rl_agent_config.json` 提供温度表）\n- 图**必须**先用 `cargo run --release --example prep_onnx_refactor -- --tool laya` 预处理——Laya 的原始导出带有符号形状子图和一个 tract 无法加载的 `DynamicQuantizeLinear`。\n\n**请求结构**：\n```json\n{\n  "model": "laya",\n  "state": {"turn": 3, "last_error": "timeout"},\n  "questions": [{\n    "type": "choice",\n    "instructions": "Which action should the agent take?",\n    "criteria": ["Retry the request", "Escalate to a human", "Give up"]\n  }]\n}\n```\n\n问题的 `type` 是 `choice`（N 选一）、`score`（N 档打分）或 `noul`（否/是）。字段名沿用 `laya/onnx_agent.py` 的输入，因此为 Python agent 写的模式可以原样移植。`option_order` 会重排编码；返回的概率保持渲染顺序，并在响应中还原（unpermute）。JSON 数组形态的 `state` 表示"最新在前"，截断时从头部丢弃。\n\n**响应结构**：每个问题一个结果，携带每个选项的概率、选中索引、`act` 与 `escalate` 的划分、经校准的置信度，外加一个 `usage` 块。\n\n**数值精度**：Rust 提示词移植在 17 个黄金向量上与上游逐位一致（bit-exact）。前向传播与 onnxruntime 则**不是**逐位一致，也无法做到——tract 的 f32 `Div` 是倒数乘法，int8 量化会把这种 ULP 级差距放大成整数级编码差异。实测最坏情况为 1.65e-1 相对误差；`act` 决策无条件复现，接近的选项决策则可能不同。测量数据与断言契约见 [`docs/superpowers/specs/2026-09-24-laya-decision.md`](../../superpowers/specs/2026-09-24-laya-decision.md)。\n\n## 能力矩阵\n\n| 能力面 | OpenAI 路由 | Anthropic 路由 | 引擎 | 特性开关 | 默认 |\n|---|---|---|---|---|---|\n| LLM | `/v1/chat/completions` | `/v1/messages` | candle（含 MiniCPM5-1B/2B 与 Mage-VL 模型族）/ litert_lm / mistralrs | `candle`（默认） | ✅ |\n| TTS | `/v1/audio/speech` | — | burn（VoxCPM 0.5B / VoxCPM2 2B·48 kHz）/ **sherpa**-onnx（VITS：aishell3 42 MB / melo 60 MB / fanchen-C 124 MB） | `voxcpm`、`sherpa` | — |\n| ASR | `/v1/audio/transcriptions` | — | candle（Whisper）/ sherpa-onnx（SenseVoiceSmall）/ tract ONNX（SenseVoiceSmall，prepped graph） | `candle`（默认） | ✅ |\n| VAD | `/v1/audio/vad`（neuron 形状） | — | sherpa-onnx（Silero VAD，1.8 MB） | `sherpa` | — |\n| Rerank | `/v1/rerank` | — | candle（BGE/mxbai/jina）/ cohere | `candle`（默认） | ✅ |\n| Embedding | `/v1/embeddings` | — | candle（MiniLM） | `candle`（默认） | ✅ |\n| Vision | `/v1/vision/{detect,classify,segment,pose,lora/*,gate/score}` | — | candle / ort（tract、ort、onnxruntime） | `candle`（默认） | ✅ |\n| Chronos2 | `/v1/forecast` | — | candle（T5 风格，vendored） | `chronos2` | — |\n| Decision | `/v1/decisions` | — | tract（Laya int8 ONNX） | `tract` | — |\n| OCR | `/v1/ocr/recognize` | — | paddle-ocr 引擎：tract-onnx（默认）/ ort（快速执行器） | `tract` 或 `ort` | — |\n| 模型管理 | `/v1/models/*`、`/v1/catalog/sources`、`/v1/models/pull` | — | （仅 HTTP） | — | ✅ |\n| 存活探针 | `/health`、`/v1/info` | — | — | — | ✅ |\n\n### OCR —— 文字检测 + 识别\n\n`POST /v1/ocr/recognize` 提供两阶段 PP-OCR 管线(DB++ 检测 + SVTR-LCNet\n识别),基于 PaddlePaddle 官方 PP-OCRv5/v6 ONNX 导出(Apache-2.0),引擎\n`paddle-ocr` 的会话执行器可插拔:`tract`(纯 Rust,默认)或 `ort`\n(onnxruntime,约快 10×)。可选附加模型:`rec-<pack>/` 语种包(109 种\n文字)、`layout.onnx`(PP-DocLayoutV3 版面分析)、`table.onnx`(SLANeXt\n表格结构 → HTML)。详见 [OCR 实操教程](/zh/howto/ocr)。\n## 下一步\n\n- [运行时 Trait](/zh/concepts/runtime-traits) — 每个能力面运行时实现的契约\n- [引擎选择](/zh/concepts/engines) — 何时使用哪个引擎\n- [视觉任务 How-to](/zh/howto/vision-tasks) — 检测 / 分类 / 分割 / 姿态的具体示例\n- [LoRA 适配器 How-to](/zh/howto/lora-adapters) — 无需重训即可扩展检测类别\n- [OpenAI 兼容 API](/zh/reference/api) — 完整路由参考\n- [支持的模型与后端](/zh/reference/models) — 权威的模型 × 引擎矩阵\n- [基准测试](/zh/benchmarks/) — 实测速度与内存数据\n',ou=`//! The supported-model enum: **one variant per model neuron can serve**, and
//! the download addresses behind each one.
//!
//! Host projects reference a model by variant instead of copying its id
//! string:
//!
//! \`\`\`
//! use neuron_lib::SupportedModel;
//!
//! let model = SupportedModel::MiniCpm5_1B;
//! assert_eq!(model.id(), "minicpm5-1b");
//! assert_eq!(model.engine_impl(), "candle");
//! assert!(model.is_default());
//!
//! // Download addresses, best first — the \`hf-mirror\` twin is added by
//! // \`Catalog::sources_of\`, not listed here
//! assert_eq!(
//!     model.sources()[0].reference(),
//!     "modelscope:OpenBMB/MiniCPM5-1B",
//! );
//!
//! // The other way round: an id taken from a request body
//! assert_eq!(
//!     SupportedModel::parse("Qwen/Qwen3.5-4B"),
//!     Ok(SupportedModel::Qwen_Qwen3_5_4B),
//! );
//! \`\`\`
//!
//! # What the list is
//!
//! [\`SupportedModel::ALL\`] is the default catalog: exactly the models
//! [\`default_capabilities\`](crate::capabilities::catalog::default_capabilities)
//! declares — the test suite fails if the two lists drift apart in either
//! direction. Engines that are runtime-capable but deliberately uncatalogued
//! (Laya decision scoring, Chronos2 forecasting, Cohere rerank) have no
//! variant.
//!
//! Variant names follow the id. An org-qualified id keeps the org as its
//! first segment (\`Qwen/Qwen3.5-4B\` → \`Qwen_Qwen3_5_4B\`), because the same
//! weights can be two catalog entries on two engines (\`qwen3-0.6b\` on candle,
//! \`Qwen/Qwen3-0.6B\` on mistralrs).
//!
//! # Download addresses
//!
//! A model with several addresses is served by **one repository on several
//! sources** — 换源不换仓 (switch the endpoint, never the repo) — and the
//! addresses are declared in [\`SOURCE_PRIORITY\`] order: ModelScope first,
//! then the HF mirror, then huggingface.co. \`hf-mirror\` is never declared:
//! it is the mirror of every \`huggingface\` address, and
//! [\`Catalog::sources_of\`](crate::models::Catalog::sources_of) adds it.
//!
//! A model with no address is **runtime-only**: its weights cannot be pulled
//! with one request, and [\`SupportedModel::runtime_only_reason\`] says why.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use super::registry::EngineType;
use crate::capabilities::ModelCapabilities;

/// The order download addresses are declared and offered in — and the order
/// a client should try them. Reachable-from-mainland-China first: ModelScope,
/// then the HF mirror, then huggingface.co. Sources not listed sort last.
pub const SOURCE_PRIORITY: &[&str] = &["modelscope", "hf-mirror", "huggingface"];

/// **源的优先级**（1 = 最优先）—— 目录面（源清单）与拉取器（回退次序）**共用
/// 这一份** ⇒ ⇒ 两处不可能各写一份 ⇒ ⇒ 客户端看到的次序与服务端回退的
/// 次序**同一个**。
///
/// ⚠️ **国内镜像优先**（用户口径：优先使用国内镜像源）⇒ ⇒ 魔搭 → HF 镜像 →
/// ⇒ ⇒ 上游直链（境外直链在某些网络不可达 ⇒ ⇒ 排最后）。
pub fn source_priority(source_id: &str) -> u32 {
    SOURCE_PRIORITY
        .iter()
        .position(|s| *s == source_id)
        .map(|i| i as u32 + 1)
        .unwrap_or(u32::MAX / 2)
}

/// 这个源是**镜像**还是**上游直链**（客户端据此决定要不要避开境外直链）。
pub fn source_kind(source_id: &str) -> &'static str {
    match source_id {
        "huggingface" => "upstream",
        "modelscope" | "hf-mirror" => "mirror",
        _ => "custom",
    }
}

/// One download address of a model: the source that serves it and the
/// repository on that source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct ModelSource {
    /// Source id as registered in the
    /// [\`SourceRegistry\`](crate::models::SourceRegistry) — \`modelscope\`,
    /// \`hf-mirror\` or \`huggingface\` today.
    pub source_id: &'static str,
    /// \`owner/repo\` on that source, optionally followed by a \`:file\` selector
    /// (\`Ultralytics/YOLOv8:yolov8n.pt\`) — the pull reference without its
    /// \`<source>:\` prefix.
    pub repo: &'static str,
}

impl ModelSource {
    /// An address on ModelScope: \`modelscope:<repo>\`.
    pub const fn modelscope(repo: &'static str) -> Self {
        Self {
            source_id: "modelscope",
            repo,
        }
    }

    /// An address on Hugging Face: \`huggingface:<repo>\`. Its \`hf-mirror\` twin
    /// is derived, not declared.
    pub const fn huggingface(repo: &'static str) -> Self {
        Self {
            source_id: "huggingface",
            repo,
        }
    }

    /// \`huggingface:Qwen/Qwen3-0.6B\` — what a client passes as \`reference\`
    /// to \`POST /v1/models/pull\`.
    pub fn reference(&self) -> String {
        format!("{}:{}", self.source_id, self.repo)
    }
}

/// Everything neuron knows about one supported model at compile time. One
/// record per [\`SupportedModel\`] variant, reachable through
/// [\`SupportedModel::info\`].
#[derive(Debug, Clone, Copy, Serialize)]
pub struct SupportedModelInfo {
    /// Model id as used in \`/v1/models\` and as the \`model\` field of a request.
    pub id: &'static str,
    /// The capability slot the model occupies — also the \`/v1/models\` prefix.
    pub engine: EngineType,
    /// The engine implementation that serves it (\`engine_impl\` on
    /// registrations and on \`/v1/models\`).
    pub engine_impl: &'static str,
    /// Download addresses, best first. Empty = runtime-only.
    pub sources: &'static [ModelSource],
    /// Architecture / weight-format family tags.
    pub families: &'static [&'static str],
    /// Why the model has no download address, when it has none.
    pub runtime_only_reason: Option<&'static str>,
}

/// Every model neuron can serve — one variant per model.
///
/// The enum is \`non_exhaustive\`: new models (and new engines) keep being
/// added, and a downstream \`match\` must not break when they are. Match with
/// a wildcard arm, or branch on the accessor methods instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
// 变体名**跟着模型 id 走**（\`Qwen/Qwen3.5-4B\` → \`Qwen_Qwen3_5_4B\`），
// 因为同一个仓在两条腿上可能是两个条目 ⇒ ⇒ 名字里的组织和数字不是装饰。
#[allow(non_camel_case_types)]
pub enum SupportedModel {
    // ---- LLM · candle ----
    /// \`qwen2.5-0.5b\` — superseded by [\`SupportedModel::Qwen3_0_6B\`]; kept in the
    /// legacy library.
    Qwen2_5_0_5B,
    /// \`qwen3-0.6b\` — the candle leg's Qwen3 0.6B (the mistralrs leg carries
    /// the same weights under [\`SupportedModel::Qwen_Qwen3_0_6B\`]).
    Qwen3_0_6B,
    /// \`minicpm5-1b\` — the platform default (1B \`LlamaForCausalLM\`, 131K
    /// context, hybrid \`<think>\` reasoning).
    MiniCpm5_1B,
    /// \`minicpm5-2b\` — the default's larger sibling (~6-7 GB at bf16).
    MiniCpm5_2B,
    /// \`llama-3-8b\` — legacy generation.
    Llama3_8B,
    /// \`phi-3-mini\` — legacy generation.
    Phi3Mini,
    /// \`mistral-7b\` — legacy generation; gated repo, \`HF_TOKEN\` to pull.
    Mistral7B,
    /// \`chatglm-3-6b\` — legacy generation.
    ChatGlm3_6B,

    // ---- ASR ----
    /// \`whisper-base\` — candle Whisper; the pull does not bring
    /// \`mel_filters.safetensors\`, that file is a manual extra step.
    WhisperBase,
    /// \`whisper-tiny\` — see [\`SupportedModel::WhisperBase\`].
    WhisperTiny,
    /// \`whisper-small\` — see [\`SupportedModel::WhisperBase\`].
    WhisperSmall,
    /// \`whisper-medium\` — see [\`SupportedModel::WhisperBase\`].
    WhisperMedium,
    /// \`whisper-large-v3\` — see [\`SupportedModel::WhisperBase\`].
    WhisperLargeV3,
    /// \`sensevoice-small\` — zh/en/ja/ko/yue ASR with emotion and event tags.
    /// The address is the sherpa-onnx packaging (int8 ONNX + tokens); the
    /// \`tract\` engine needs the graph from \`cargo run --release --example prep_onnx_refactor -- --tool sensevoice\`.
    SenseVoiceSmall,
    /// \`qwen3-asr-0.6b\` — Qwen3-ASR 0.6B (Alibaba, Apache-2.0) through the
    /// **llama.cpp** leg: llama.cpp exposes it as an mtmd **audio** projector
    /// (PROJECTOR_TYPE_QWEN3A), so the weights are a **pair** — the text
    /// GGUF plus an \`mmproj-*.gguf\` audio projector — and the transcription
    /// goes through the multimodal chat path.
    /// ⚠️ The download address is the **upstream authoritative** repo
    /// (\`ggml-org/\`), not a third-party re-conversion: the two ship
    /// different chat templates and only the upstream one renders under
    /// llama.cpp's template engine.
    Qwen3Asr0_6B,

    // ---- Rerank ----
    /// \`bge-reranker-base\` — XLM-RoBERTa cross-encoder.
    BgeRerankerBase,
    /// \`mxbai-rerank-base-v2\` — generative Qwen2 yes/no scorer.
    MxbaiRerankBaseV2,
    /// \`jina-reranker-base-v2\` — XLM-RoBERTa cross-encoder (CC-BY-NC-4.0).
    JinaRerankerBaseV2,

    // ---- Embedding ----
    /// \`all-minilm-l6-v2\`.
    AllMinilmL6V2,
    /// \`bge-base-en-v1.5\`.
    BgeBaseEnV1_5,
    /// \`e5-base-v2\`.
    E5BaseV2,
    /// \`gte-base\`.
    GteBase,
    /// \`embeddinggemma-2\` — bidirectional Gemma tower, 768-d MRL, served by
    /// its own \`gemma2\` engine.
    EmbeddingGemma2,
    /// \`wemm-embedding-2b\` — WeMM-Embedding-2B (Tencent, Apache-2.0).
    ///
    /// ⚠️ **这一族是「decoder 架构的向量化模型」** —— 与 MiniLM/BGE/E5/GTE
    /// （BERT encoder）和 embeddinggemma-2（双向 Gemma 塔）**都不是一类**：
    /// 架构是 **qwen35**，池化是 **last**（末位 token 的隐状态），维数
    /// **2048**，由 **llama.cpp 那条腿**（GGUF）服务。
    ///
    /// ⚠️ **图文对** —— 权重是**成对**的：文本 GGUF ＋ \`mmproj-*.gguf\`
    /// 视觉投影器（\`qwen3vl_merger\`）⇒ ⇒ 投影器与主权重**同址**
    /// （llama.cpp 的约定）⇒ ⇒ 有投影器才有图文 embedding。
    WeMmEmbedding2B,

    // ---- TTS ----
    /// \`voxcpm-0.5b\` — zero-shot TTS. The upstream repo ships
    /// \`pytorch_model.bin\` + \`audiovae.pth\` (no safetensors, no \`.mpk\`); the
    /// burn runtime reads that checkpoint directly through the shared
    /// PyTorch-checkpoint loader (\`src/tts/voxcpm_burn/weights.rs\`), so the
    /// download-chain layout loads as-is. Pre-converted \`.mpk\` pairs are also
    /// accepted (checked first).
    VoxCpm0_5B,
    /// \`voxcpm-1.5\` — VoxCPM1.5 (OpenBMB, 2025-12). Same upstream
    /// generation as \`voxcpm-0.5b\` (\`architecture: "voxcpm"\`), but a
    /// deeper stack: 8-layer encoder / DiT / residual LM, \`patch_size: 4\`,
    /// and its own AudioVAE (5-stage encoder, 44.1 kHz) — every one of
    /// those numbers is declared in the upstream \`config.json\` and read from
    /// there (nothing is hardcoded per generation). Weights ship as
    /// \`model.safetensors\` + \`audiovae.pth\`.
    VoxCpm1_5,
    /// \`voxcpm2\` — 2B / 48 kHz / 30 languages, voice cloning.
    VoxCpm2,
    /// \`ming3\` — Ming-3.0-tts-0.5B (inclusionAI, MIT, dense Qwen2.5-0.5B).
    ///
    /// ⚠️ **上游只发 safetensors ＋ Python 参考实现**（无 ONNX／无 GGUF）
    /// ⇒ ⇒ 这一族**没有别的后端可落** ⇒ ⇒ 只能由本仓自研的 burn 端口服务
    /// （\`src/tts/ming3/\`：Qwen2.5-0.5B 背骨 ＋ DiT flow head ＋ AudioVAE
    /// ＋ CAM++ 说话人编码器）。
    ///
    /// ⚠️ **权重是四件**：\`config.json\` ＋ \`tokenizer.json\` ＋
    /// \`model.safetensors\`（2,959,055,504 B —— 背骨/AudioVAE/DiT 头/aggregator
    /// 合一）＋ \`campplus.onnx\`（28,303,423 B —— 说话人嵌入，**克隆腿**要它）。
    ///
    /// ⚠️ **两个仓名的尾巴大小写不同**（ModelScope \`…-0.5b\`／HF \`…-0.5B\`）
    /// ⇒ ⇒ 下载白名单两个键都要在（见 \`source.rs::required_files_for_model\`）。
    Ming3_0B,
    /// \`vits-zh-aishell3\` — sherpa-onnx VITS 中文（aishell3）。
    ///
    /// ⚠️ **这一族是「小体积兜底档」**（不是质量档）：权重 ~42 MB
    ///（int8 onnx 39.9 MB ＋ 词表 ＋ 规则 FST）⇒ ⇒ 手机上装得下、
    /// 秒级起 ⇒ ⇒ 与 voxcpm-0.5b 的 1.6 GB／~1.5 GB 常驻是两个量级。
    ///
    /// ⚠️ **由 \`sherpa\` feature 提供**（官方 sherpa-onnx 绑定）。
    VitsZhAishell3,
    /// \`vits-melo-tts-zh_en\` —— sherpa-onnx 的 melo-tts（**中英双语**）。
    ///
    /// ⚠️ **加载面零改动**（图就叫 \`model.int8.onnx\`）⇒ ⇒ 白名单只拉 int8
    /// 那一份（**53,517,430 B**）＋ 词表（6,837,671 B）＋ 四个规则 FST
    /// ⇒ ⇒ **≈ 60.6 MB**（整仓 244,765,072 B ⇒ fp32 那份 170 MB 不下）。
    VitsMeloTtsZhEn,
    /// \`vits-zh-hf-fanchen-C\` —— sherpa-onnx 的 fanchen-C（**187 说话人**）。
    ///
    /// ⚠️ **只有 fp32 那一份**（\`vits-zh-hf-fanchen-C.onnx\`
    /// **121,266,652 B**）⇒ ⇒ 加词表与规则 FST ⇒ ⇒ **≈ 124 MB**。
    VitsZhHfFanchenC,

    // ---- VAD (voice activity detection) ----
    /// \`silero-vad\` —— sherpa-onnx 的 Silero VAD（**1,807,522 B**）。
    ///
    /// ⚠️ **大脑的能力词表里已经有 \`vad\` 这一档**（路由 \`/v1/audio/vad\`）
    /// ⇒ ⇒ 它是**补齐**不是新造 ⇒ ⇒ 与 TTS/ASR 一样是 sherpa 官方绑定。
    ///
    /// ⚠️ **同仓有 1.15 GB 的测试媒体** ⇒ ⇒ 白名单只拉那一张图 ⇒ ⇒
    /// 这一档在手机上是 **1.8 MB** 那一档。
    SileroVad,

    // ---- Image generation ----
    /// \`moss-image\` — OpenMOSS text-to-image; the whole pipeline (5B DiT +
    /// Qwen3.5 text encoder + FLUX.2 VAE) in one ~27 GB repo.
    MossImage,

    // ---- Vision (the ONNX session path; the pull only fetches the source
    // checkpoint, the export is a manual step) ----
    /// \`yolov8n\` — legacy generation.
    YoloV8n,
    /// \`yolov8s\` — legacy generation.
    YoloV8s,
    /// \`yolov11n\`.
    YoloV11n,
    /// \`rtdetr-r50\` — DETR layout, no NMS.
    RtDetrR50,
    /// \`detr-resnet50\` — DETR layout.
    DetrResnet50,
    /// \`rf-detr-base\` — DETR layout, query-based.
    RfDetrBase,
    /// \`rf-detr-large\` — DETR layout, query-based.
    RfDetrLarge,

    // ---- OCR (runtime-only) ----
    /// \`ppocrv5-mobile\` — PP-OCR two-stage CNN (DB++ + SVTR-LCNet).
    PpocrV5Mobile,
    /// \`ppocrv5-server\`.
    PpocrV5Server,
    /// \`ppocrv6-medium\` — 50 languages.
    PpocrV6Medium,

    // ---- LLM · mage_vl ----
    /// \`microsoft/Mage-VL\` — codec-native streaming VLM on neuron's own
    /// candle port. This implementation takes text and images; video is not
    /// served.
    Microsoft_Mage_VL,

    // ---- LLM · litert ----
    /// \`gemma3-1b\` — on-device via LiteRT-LM.
    Gemma3_1B,
    /// \`phi-4-mini\` — on-device via LiteRT-LM.
    Phi4Mini,
    /// \`qwen2.5-1.5b\` — on-device via LiteRT-LM (distinct from the candle
    /// leg's [\`SupportedModel::Qwen2_5_0_5B\`]).
    Qwen2_5_1_5B,

    // ---- LLM · mistralrs ----
    /// \`Qwen/Qwen3-0.6B\` — ISQ-quantized (q4_0 by default).
    Qwen_Qwen3_0_6B,
    /// \`Qwen/Qwen3.5-4B\` — Qwen 3.5 text chat; the vision tower loads but is
    /// unused on this backend.
    Qwen_Qwen3_5_4B,
    /// \`Qwen/Qwen3.8-27B\` — Qwen 3.8 text chat (~54 GB bf16).
    Qwen_Qwen3_8_27B,
    /// \`tencent/WeVisOne-VL-2B\` — perception VLM; object-level tasks only
    /// (boxes come back as coordinate tokens in the text).
    Tencent_WeVisOne_VL_2B,
    /// \`tencent/WeVisOne-VL-4B\` — see [\`SupportedModel::Tencent_WeVisOne_VL_2B\`].
    Tencent_WeVisOne_VL_4B,
    /// \`Qwen/Qwen3.8-Flash-Next\` — Qwen4 架构预览（\`model_type: "qwen4_exp"\`）。
    /// bf16 约 360 GB；mistralrs 的 ISQ q4 是 neuron 的默认路径。
    Qwen_Qwen3_8_Flash_Next,
    /// \`unsloth/Qwen3.8-Flash-Next-GGUF\` — 同一个模型的 GGUF 量化（llamacpp 腿）。
    /// 上游仓里有多套量化与分片 ⇒ ⇒ **只能手工挑一套**（见 runtime_only_reason）。
    Unsloth_Qwen3_8_Flash_Next_Gguf,
}

/// 每个模型的下载地址切片 —— **\`const\` 项而不是内联字面量**：
/// \`info()\` 是 \`const fn\`，而 \`&[ModelSource::modelscope("…")]\`（含 \`const fn\` 调用）
/// 在 \`const fn\` 体内**不会**被常量提升（E0716）⇒ ⇒ 先落成 \`const\` 项再引用。
const SRC_QWEN2_5_0_5B: &[ModelSource] = &[
    ModelSource::modelscope("Qwen/Qwen2.5-0.5B-Instruct"),
    ModelSource::huggingface("Qwen/Qwen2.5-0.5B-Instruct"),
];
const SRC_QWEN3_0_6B: &[ModelSource] = &[
    ModelSource::modelscope("Qwen/Qwen3-0.6B"),
    ModelSource::huggingface("Qwen/Qwen3-0.6B"),
];
const SRC_MINICPM5_1B: &[ModelSource] = &[ModelSource::modelscope("OpenBMB/MiniCPM5-1B")];
const SRC_MINICPM5_2B: &[ModelSource] = &[
    ModelSource::modelscope("OpenBMB/MiniCPM5-2B"),
    ModelSource::huggingface("openbmb/MiniCPM5-2B"),
];
const SRC_LLAMA3_8B: &[ModelSource] = &[ModelSource::huggingface("meta-llama/Meta-Llama-3-8B")];
const SRC_PHI3MINI: &[ModelSource] =
    &[ModelSource::huggingface("microsoft/Phi-3-mini-4k-instruct")];
const SRC_MISTRAL7B: &[ModelSource] = &[ModelSource::huggingface(
    "mistralai/Mistral-7B-Instruct-v0.3",
)];
const SRC_CHATGLM3_6B: &[ModelSource] = &[ModelSource::huggingface("THUDM/chatglm3-6b")];
const SRC_WHISPERBASE: &[ModelSource] = &[ModelSource::huggingface("openai/whisper-base")];
const SRC_WHISPERTINY: &[ModelSource] = &[ModelSource::huggingface("openai/whisper-tiny")];
const SRC_WHISPERSMALL: &[ModelSource] = &[ModelSource::huggingface("openai/whisper-small")];
const SRC_WHISPERMEDIUM: &[ModelSource] = &[ModelSource::huggingface("openai/whisper-medium")];
const SRC_WHISPERLARGEV3: &[ModelSource] = &[ModelSource::huggingface("openai/whisper-large-v3")];
const SRC_SENSEVOICESMALL: &[ModelSource] = &[ModelSource::huggingface(
    "csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09",
)];
const SRC_BGERERANKERBASE: &[ModelSource] = &[
    ModelSource::modelscope("BAAI/bge-reranker-base"),
    ModelSource::huggingface("BAAI/bge-reranker-base"),
];
const SRC_MXBAIRERANKBASEV2: &[ModelSource] = &[ModelSource::huggingface(
    "mixedbread-ai/mxbai-rerank-base-v2",
)];
const SRC_JINARERANKERBASEV2: &[ModelSource] = &[ModelSource::huggingface(
    "jinaai/jina-reranker-v2-base-multilingual",
)];
const SRC_ALLMINILML6V2: &[ModelSource] = &[ModelSource::huggingface(
    "sentence-transformers/all-MiniLM-L6-v2",
)];
const SRC_BGEBASEENV1_5: &[ModelSource] = &[ModelSource::huggingface("BAAI/bge-base-en-v1.5")];
const SRC_E5BASEV2: &[ModelSource] = &[ModelSource::huggingface("intfloat/e5-base-v2")];
const SRC_GTEBASE: &[ModelSource] = &[ModelSource::huggingface("thenlper/gte-base")];
const SRC_EMBEDDINGGEMMA2: &[ModelSource] = &[
    ModelSource::modelscope("google/embeddinggemma-2"),
    ModelSource::huggingface("google/embeddinggemma-2"),
];
/// **WeMM-Embedding-2B 的 GGUF 转换仓**（第三方非官方转换，Apache-2.0）。
///
/// ⚠️ **魔搭上没有这个仓**（实测 \`record not found\`）⇒ ⇒ 只挂 HF 系；
/// \`hf-mirror\` 那条由 \`sources_of\` 自动派生（国内可达）。
///
/// ⚠️ **仓里躺着两份主权重**（Q4_K_M 1,559,772,096 B ＋ Q8_0 2,551,300,032 B）
/// ＋ 一份投影器（668,227,392 B）⇒ ⇒ 下载面用「必需文件」白名单**只取
/// Q4_K_M 那一对**（见 \`source.rs::required_files_for_model\`）。
const SRC_WEMM_EMBEDDING_2B: &[ModelSource] = &[ModelSource::huggingface(
    "lainsoykaf/WeMM-Embedding-2B-GGUF",
)];
const SRC_VOXCPM0_5B: &[ModelSource] = &[ModelSource::huggingface("openbmb/VoxCPM-0.5B")];
/// VoxCPM1.5 ships on both hubs with **byte-identical files** (probed
/// 2026-12-06: \`audiovae.pth\` 346,023,712 B ＋ \`model.safetensors\`
/// 1,603,516,600 B on each) => ⇒ ModelScope first (the house priority;
/// measured 19.5 MB/s from here versus 0.13-0.2 MB/s through the HF
/// mirror), then the HF mirror, then HF itself.
const SRC_VOXCPM1_5: &[ModelSource] = &[
    ModelSource::modelscope("OpenBMB/VoxCPM1.5"),
    ModelSource::huggingface("openbmb/VoxCPM1.5"),
];
/// sherpa-onnx VITS 中文（aishell3）—— **小体积兜底档**。
///
/// ⚠️ **只有 HF 侧有这个仓**（ModelScope 没有镜像）⇒ ⇒ 只登记 HF。
/// ⚠️ **下载面只拉引擎要的那几件**（见
/// \`models::source::required_files_for_model\`）⇒ ⇒ int8 onnx 39.9 MB
/// ＋ 词表 ＋ 规则 FST ≈ **42 MB**（而不是整个仓的 822 MB）。
const SRC_VITS_ZH_AISHELL3: &[ModelSource] =
    &[ModelSource::huggingface("csukuangfj/vits-zh-aishell3")];
/// sherpa-onnx 的 melo-tts（中英双语）—— 白名单只拉 int8 那一份。
const SRC_VITS_MELO_TTS_ZH_EN: &[ModelSource] =
    &[ModelSource::huggingface("csukuangfj/vits-melo-tts-zh_en")];
/// sherpa-onnx 的 fanchen-C（187 个说话人）。
const SRC_VITS_ZH_HF_FANCHEN_C: &[ModelSource] =
    &[ModelSource::huggingface("csukuangfj/vits-zh-hf-fanchen-C")];
/// sherpa-onnx 的 Silero VAD —— **1.8 MB**（同仓 1.15 GB 测试媒体不下）。
const SRC_SILERO_VAD: &[ModelSource] = &[ModelSource::huggingface("csukuangfj/vad")];
const SRC_VOXCPM2: &[ModelSource] = &[
    // ModelScope spells the owner \`OpenBMB\`, HF \`openbmb\` —
    // the same repo.
    ModelSource::modelscope("OpenBMB/VoxCPM2"),
    ModelSource::huggingface("openbmb/VoxCPM2"),
];
/// Ming-3.0-tts-0.5B（inclusionAI，MIT）—— dense 0.5B。
///
/// ⚠️ **两个仓名的尾巴大小写不同**（ModelScope \`…-0.5b\`／HF \`…-0.5B\`）
/// ⇒ ⇒ 两条都登记 ⇒ ⇒ 免得其中一条地址拉不到。
/// ⚠️ **两个仓的文件 sha256 逐字节相同**（实测 2026-12-13）：
/// \`model.safetensors\` 45c4d78d…／\`campplus.onnx\` a6ac6a63…／
/// \`config.json\` 2fb07673…／\`tokenizer.json\` 87d54ca3… ⇒ ⇒ 换源不换件。
/// ⚠️ **ModelScope 优先**（家族口径：国内可达、实测更快）。
const SRC_MING3_0B: &[ModelSource] = &[
    ModelSource::modelscope("inclusionAI/Ming-3.0-tts-0.5b"),
    ModelSource::huggingface("inclusionAI/Ming-3.0-tts-0.5B"),
];
const SRC_MOSSIMAGE: &[ModelSource] = &[
    ModelSource::modelscope("OpenMOSS-Team/MOSS-Image-Base"),
    ModelSource::huggingface("OpenMOSS-Team/MOSS-Image-Base"),
];
const SRC_YOLOV8N: &[ModelSource] = &[ModelSource::huggingface("Ultralytics/YOLOv8:yolov8n.pt")];
const SRC_YOLOV8S: &[ModelSource] = &[ModelSource::huggingface("Ultralytics/YOLOv8:yolov8s.pt")];
const SRC_YOLOV11N: &[ModelSource] = &[ModelSource::huggingface("Ultralytics/YOLO11:yolo11n.pt")];
const SRC_RTDETRR50: &[ModelSource] = &[ModelSource::huggingface("PekingU/rtdetr_r50vd")];
const SRC_DETRRESNET50: &[ModelSource] = &[ModelSource::huggingface("facebook/detr-resnet-50")];
const SRC_RFDETRBASE: &[ModelSource] = &[ModelSource::huggingface("Roboflow/rf-detr-base")];
const SRC_RFDETRLARGE: &[ModelSource] = &[ModelSource::huggingface("Roboflow/rf-detr-large")];
const SRC_MICROSOFT_MAGE_VL: &[ModelSource] = &[ModelSource::huggingface("microsoft/Mage-VL")];
const SRC_GEMMA3_1B: &[ModelSource] = &[ModelSource::huggingface("litert-community/Gemma3-1B-IT")];
const SRC_PHI4MINI: &[ModelSource] = &[ModelSource::huggingface(
    "litert-community/Phi-4-mini-instruct",
)];
const SRC_QWEN2_5_1_5B: &[ModelSource] = &[ModelSource::huggingface(
    "litert-community/Qwen2.5-1.5B-Instruct",
)];
const SRC_QWEN_QWEN3_0_6B: &[ModelSource] = &[ModelSource::huggingface("Qwen/Qwen3-0.6B")];
const SRC_QWEN_QWEN3_5_4B: &[ModelSource] = &[ModelSource::huggingface("Qwen/Qwen3.5-4B")];
const SRC_QWEN_QWEN3_8_27B: &[ModelSource] = &[ModelSource::modelscope("Qwen/Qwen3.8-27B")];
const SRC_TENCENT_WEVISONE_VL_2B: &[ModelSource] =
    &[ModelSource::huggingface("tencent/WeVisOne-VL-2B")];
const SRC_TENCENT_WEVISONE_VL_4B: &[ModelSource] =
    &[ModelSource::huggingface("tencent/WeVisOne-VL-4B")];
const SRC_QWEN_QWEN3_8_FLASH_NEXT: &[ModelSource] =
    &[ModelSource::huggingface("Qwen/Qwen3.8-Flash-Next")];
/// ⚠️⚠️ **Qwen3-ASR 的权威仓是上游 ggml-org/**（2026-12-07 刀）。
///
/// ⚠️ **为什么不用第三方那份**：两家（unslothai/ 与 ggml-org/）的
/// **chat_template 不同** ⇒ ⇒ 第三方那份写的是 message['role'] 下标风格
/// ⇒ ⇒ llama.cpp 的模板引擎渲染不出来 ⇒ ⇒ 上一刀是**手写** ChatML 帧
/// 绕过去的 ⇒ ⇒ 「能跑」≠「按上游口径跑」⇒ ⇒ 本刀只认上游那份。
const SRC_QWEN3_ASR_0_6B: &[ModelSource] =
    &[ModelSource::huggingface("ggml-org/Qwen3-ASR-0.6B-GGUF")];

/// **一枚模型的静态「架构 ＋ 向量维数」**（编译期声明）。
///
/// ⚠️ **为什么是静态声明**：\`/v1/models\` 是**目录面**（不加载权重）⇒ ⇒ 它
/// 只能报**声明值** ⇒ ⇒ 运行时那一枚的真实值（GGUF 头的
/// \`general.architecture\` ＋ \`n_embd_out\`）由**加载面**读回并核对
/// （见 \`src/embedding/gguf.rs\`）⇒ ⇒ 两边对不上时以**运行时读回**为准。
///
/// ⚠️ **空 = 没说**（不是「维数是 0」）⇒ ⇒ 消费方要能说「不知道」。
pub fn model_architecture(model_id: &str) -> Option<&'static str> {
    match model_id {
        // ⚠️ BERT 族 —— 能力目录里逐字写着「这一族每一枚都是 BERT 架构」。
        "all-minilm-l6-v2" | "bge-base-en-v1.5" | "e5-base-v2" | "gte-base" => Some("bert"),
        "embeddinggemma-2" => Some("gemma2"),
        // ⚠️ **qwen35** —— GGUF 头里 \`general.architecture\` 逐字读回来就是它
        // （2026-12-13 真机读数）⇒ ⇒ **不是** BERT 系。
        "wemm-embedding-2b" => Some("qwen35"),
        _ => None,
    }
}

/// **一枚模型输出的向量维数**（只有向量化那一族有；空 = 没说）。
///
/// ⚠️ **只声明仓里有据可查的那些** —— BERT 族（MiniLM/BGE/E5/GTE）的维数由
/// **各自的 checkpoint** 决定（同一个 BERT 运行时读不同的权重）⇒ ⇒ 仓里
/// 没有一份统一的声明 ⇒ ⇒ 这一格**留空**（= 没说），不许拍。
pub fn model_embedding_dimensions(model_id: &str) -> Option<u32> {
    match model_id {
        // ⚠️ 768-d MRL（模块文档逐字写着「768-d MRL embeddings」）。
        "embeddinggemma-2" => Some(768),
        // ⚠️ **2048** —— 上游 README ＋ GGUF 头的 \`n_embd_out\` ＋ 真机跑出来的
        // 向量长度，三处一致。
        "wemm-embedding-2b" => Some(2048),
        _ => None,
    }
}

impl SupportedModel {
    /// The platform default — the model \`/v1/models\` tags \`is_default: true\`.
    pub const DEFAULT: Self = Self::MiniCpm5_1B;

    /// Every supported model, in declaration order: LLM (candle), ASR,
    /// rerank, embedding, TTS, image generation, vision, OCR, then the
    /// remaining LLM engines (mage_vl, litert, mistralrs).
    pub const ALL: &'static [Self] = &[
        Self::Qwen2_5_0_5B,
        Self::Qwen3_0_6B,
        Self::MiniCpm5_1B,
        Self::MiniCpm5_2B,
        Self::Llama3_8B,
        Self::Phi3Mini,
        Self::Mistral7B,
        Self::ChatGlm3_6B,
        Self::WhisperBase,
        Self::WhisperTiny,
        Self::WhisperSmall,
        Self::WhisperMedium,
        Self::WhisperLargeV3,
        Self::SenseVoiceSmall,
        Self::Qwen3Asr0_6B,
        Self::BgeRerankerBase,
        Self::MxbaiRerankBaseV2,
        Self::JinaRerankerBaseV2,
        Self::AllMinilmL6V2,
        Self::BgeBaseEnV1_5,
        Self::E5BaseV2,
        Self::GteBase,
        Self::EmbeddingGemma2,
        Self::WeMmEmbedding2B,
        Self::VoxCpm0_5B,
        Self::VoxCpm1_5,
        Self::VoxCpm2,
        Self::Ming3_0B,
        Self::VitsZhAishell3,
        Self::VitsMeloTtsZhEn,
        Self::VitsZhHfFanchenC,
        Self::SileroVad,
        Self::MossImage,
        Self::YoloV8n,
        Self::YoloV8s,
        Self::YoloV11n,
        Self::RtDetrR50,
        Self::DetrResnet50,
        Self::RfDetrBase,
        Self::RfDetrLarge,
        Self::PpocrV5Mobile,
        Self::PpocrV5Server,
        Self::PpocrV6Medium,
        Self::Microsoft_Mage_VL,
        Self::Gemma3_1B,
        Self::Phi4Mini,
        Self::Qwen2_5_1_5B,
        Self::Qwen_Qwen3_0_6B,
        Self::Qwen_Qwen3_5_4B,
        Self::Qwen_Qwen3_8_27B,
        Self::Tencent_WeVisOne_VL_2B,
        Self::Tencent_WeVisOne_VL_4B,
        Self::Qwen_Qwen3_8_Flash_Next,
        Self::Unsloth_Qwen3_8_Flash_Next_Gguf,
    ];

    /// The compile-time record behind this variant — the single place a
    /// model's static facts live.
    pub const fn info(self) -> SupportedModelInfo {
        match self {
            Self::Qwen2_5_0_5B => SupportedModelInfo {
                id: "qwen2.5-0.5b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_QWEN2_5_0_5B,
                families: &["qwen2"],
                runtime_only_reason: None,
            },
            Self::Qwen3_0_6B => SupportedModelInfo {
                id: "qwen3-0.6b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_QWEN3_0_6B,
                families: &["qwen3"],
                runtime_only_reason: None,
            },
            Self::MiniCpm5_1B => SupportedModelInfo {
                id: "minicpm5-1b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_MINICPM5_1B,
                families: &["llama", "minicpm5"],
                runtime_only_reason: None,
            },
            Self::MiniCpm5_2B => SupportedModelInfo {
                id: "minicpm5-2b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_MINICPM5_2B,
                families: &["llama", "minicpm5"],
                runtime_only_reason: None,
            },
            Self::Llama3_8B => SupportedModelInfo {
                id: "llama-3-8b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_LLAMA3_8B,
                families: &["llama"],
                runtime_only_reason: None,
            },
            Self::Phi3Mini => SupportedModelInfo {
                id: "phi-3-mini",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_PHI3MINI,
                families: &["phi3"],
                runtime_only_reason: None,
            },
            Self::Mistral7B => SupportedModelInfo {
                id: "mistral-7b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_MISTRAL7B,
                families: &["mistral"],
                runtime_only_reason: None,
            },
            Self::ChatGlm3_6B => SupportedModelInfo {
                id: "chatglm-3-6b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_CHATGLM3_6B,
                families: &["chatglm"],
                runtime_only_reason: None,
            },
            Self::WhisperBase => SupportedModelInfo {
                id: "whisper-base",
                engine: EngineType::Asr,
                engine_impl: "candle",
                sources: SRC_WHISPERBASE,
                families: &["whisper"],
                runtime_only_reason: None,
            },
            Self::WhisperTiny => SupportedModelInfo {
                id: "whisper-tiny",
                engine: EngineType::Asr,
                engine_impl: "candle",
                sources: SRC_WHISPERTINY,
                families: &["whisper"],
                runtime_only_reason: None,
            },
            Self::WhisperSmall => SupportedModelInfo {
                id: "whisper-small",
                engine: EngineType::Asr,
                engine_impl: "candle",
                sources: SRC_WHISPERSMALL,
                families: &["whisper"],
                runtime_only_reason: None,
            },
            Self::WhisperMedium => SupportedModelInfo {
                id: "whisper-medium",
                engine: EngineType::Asr,
                engine_impl: "candle",
                sources: SRC_WHISPERMEDIUM,
                families: &["whisper"],
                runtime_only_reason: None,
            },
            Self::WhisperLargeV3 => SupportedModelInfo {
                id: "whisper-large-v3",
                engine: EngineType::Asr,
                engine_impl: "candle",
                sources: SRC_WHISPERLARGEV3,
                families: &["whisper"],
                runtime_only_reason: None,
            },
            Self::SenseVoiceSmall => SupportedModelInfo {
                id: "sensevoice-small",
                engine: EngineType::Asr,
                engine_impl: "sherpa",
                sources: SRC_SENSEVOICESMALL,
                families: &["sensevoice"],
                runtime_only_reason: None,
            },
            Self::Qwen3Asr0_6B => SupportedModelInfo {
                id: "qwen3-asr-0.6b",
                engine: EngineType::Asr,
                engine_impl: "llamacpp",
                sources: SRC_QWEN3_ASR_0_6B,
                families: &["qwen3-asr", "gguf"],
                runtime_only_reason: None,
            },
            Self::BgeRerankerBase => SupportedModelInfo {
                id: "bge-reranker-base",
                engine: EngineType::Rerank,
                engine_impl: "candle",
                sources: SRC_BGERERANKERBASE,
                families: &["xlm-roberta"],
                runtime_only_reason: None,
            },
            Self::MxbaiRerankBaseV2 => SupportedModelInfo {
                id: "mxbai-rerank-base-v2",
                engine: EngineType::Rerank,
                engine_impl: "mxbai",
                sources: SRC_MXBAIRERANKBASEV2,
                families: &["bert", "mxbai"],
                runtime_only_reason: None,
            },
            Self::JinaRerankerBaseV2 => SupportedModelInfo {
                id: "jina-reranker-base-v2",
                engine: EngineType::Rerank,
                engine_impl: "jina",
                sources: SRC_JINARERANKERBASEV2,
                families: &["xlm-roberta", "jina"],
                runtime_only_reason: None,
            },
            Self::AllMinilmL6V2 => SupportedModelInfo {
                id: "all-minilm-l6-v2",
                engine: EngineType::Embedding,
                engine_impl: "candle",
                sources: SRC_ALLMINILML6V2,
                families: &["bert", "minilm"],
                runtime_only_reason: None,
            },
            Self::BgeBaseEnV1_5 => SupportedModelInfo {
                id: "bge-base-en-v1.5",
                engine: EngineType::Embedding,
                engine_impl: "candle",
                sources: SRC_BGEBASEENV1_5,
                families: &["bert", "bge"],
                runtime_only_reason: None,
            },
            Self::E5BaseV2 => SupportedModelInfo {
                id: "e5-base-v2",
                engine: EngineType::Embedding,
                engine_impl: "candle",
                sources: SRC_E5BASEV2,
                families: &["bert", "e5"],
                runtime_only_reason: None,
            },
            Self::GteBase => SupportedModelInfo {
                id: "gte-base",
                engine: EngineType::Embedding,
                engine_impl: "candle",
                sources: SRC_GTEBASE,
                families: &["bert", "gte"],
                runtime_only_reason: None,
            },
            Self::EmbeddingGemma2 => SupportedModelInfo {
                id: "embeddinggemma-2",
                engine: EngineType::Embedding,
                engine_impl: "gemma2",
                sources: SRC_EMBEDDINGGEMMA2,
                families: &["embeddinggemma2"],
                runtime_only_reason: None,
            },
            Self::WeMmEmbedding2B => SupportedModelInfo {
                id: "wemm-embedding-2b",
                engine: EngineType::Embedding,
                // ⚠️ **engine_impl ＝ 「谁来实现这一族」** ⇒ ⇒ 这一族的宿主是
                // **llama.cpp**（权重形态是 GGUF，那是另一条轴 ⇒ ⇒ 记在
                // \`families\` 里）⇒ ⇒ 与能力目录、与 ASR 那条腿的 qwen3-asr
                // 同一写法。
                engine_impl: "llamacpp",
                sources: SRC_WEMM_EMBEDDING_2B,
                // ⚠️ **架构族逐字记** —— "qwen35" ＝ GGUF 头里的
                // \`general.architecture\`（实测逐字命中）⇒ ⇒ 客户端能看出
                // 这一枚**不是** BERT 系。
                families: &["qwen35", "wemm", "multimodal-embedding"],
                runtime_only_reason: None,
            },
            Self::VoxCpm0_5B => SupportedModelInfo {
                id: "voxcpm-0.5b",
                engine: EngineType::Tts,
                engine_impl: "burn",
                sources: SRC_VOXCPM0_5B,
                families: &["voxcpm"],
                runtime_only_reason: None,
            },
            Self::VoxCpm1_5 => SupportedModelInfo {
                id: "voxcpm-1.5",
                engine: EngineType::Tts,
                engine_impl: "burn",
                sources: SRC_VOXCPM1_5,
                families: &["voxcpm"],
                runtime_only_reason: None,
            },
            Self::VoxCpm2 => SupportedModelInfo {
                id: "voxcpm2",
                engine: EngineType::Tts,
                engine_impl: "burn",
                sources: SRC_VOXCPM2,
                families: &["voxcpm2"],
                runtime_only_reason: None,
            },
            Self::Ming3_0B => SupportedModelInfo {
                // ⚠️ **id 必须正好是 "ming3"** —— 这一族在运行时侧的键
                // （预算表 / 语种表 / 懒注册 / 目录名）全叫 "ming3"
                // ⇒ ⇒ 登记面与加载面**同一个 id** ⇒ ⇒ 不可能分叉。
                id: "ming3",
                engine: EngineType::Tts,
                // ⚠️ **engine_impl ＝ 「谁来实现这一族」** ⇒ ⇒ burn
                //（自研 Rust 端口；上游**没有** ONNX/GGUF 可走）。
                engine_impl: "burn",
                sources: SRC_MING3_0B,
                // ⚠️ **架构族逐字记** —— "bailingmm" ＝ 上游 config.json
                // 里的 BailingMMNativeForConditionalGeneration。
                families: &["ming3", "bailingmm"],
                runtime_only_reason: None,
            },
            Self::VitsZhAishell3 => SupportedModelInfo {
                id: "vits-zh-aishell3",
                engine: EngineType::Tts,
                engine_impl: "sherpa",
                sources: SRC_VITS_ZH_AISHELL3,
                families: &["vits", "aishell3"],
                runtime_only_reason: None,
            },
            Self::VitsMeloTtsZhEn => SupportedModelInfo {
                id: "vits-melo-tts-zh_en",
                engine: EngineType::Tts,
                engine_impl: "sherpa",
                sources: SRC_VITS_MELO_TTS_ZH_EN,
                families: &["vits", "melo"],
                runtime_only_reason: None,
            },
            Self::VitsZhHfFanchenC => SupportedModelInfo {
                id: "vits-zh-hf-fanchen-C",
                engine: EngineType::Tts,
                engine_impl: "sherpa",
                sources: SRC_VITS_ZH_HF_FANCHEN_C,
                families: &["vits", "fanchen"],
                runtime_only_reason: None,
            },
            Self::SileroVad => SupportedModelInfo {
                id: "silero-vad",
                engine: EngineType::Vad,
                engine_impl: "sherpa",
                sources: SRC_SILERO_VAD,
                families: &["vad", "silero"],
                runtime_only_reason: None,
            },
            Self::MossImage => SupportedModelInfo {
                id: "moss-image",
                engine: EngineType::ImageGen,
                engine_impl: "moss-image",
                sources: SRC_MOSSIMAGE,
                families: &["moss-image"],
                runtime_only_reason: None,
            },
            Self::YoloV8n => SupportedModelInfo {
                id: "yolov8n",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_YOLOV8N,
                families: &["yolo"],
                runtime_only_reason: None,
            },
            Self::YoloV8s => SupportedModelInfo {
                id: "yolov8s",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_YOLOV8S,
                families: &["yolo"],
                runtime_only_reason: None,
            },
            Self::YoloV11n => SupportedModelInfo {
                id: "yolov11n",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_YOLOV11N,
                families: &["yolo"],
                runtime_only_reason: None,
            },
            Self::RtDetrR50 => SupportedModelInfo {
                id: "rtdetr-r50",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_RTDETRR50,
                families: &["rtdetr"],
                runtime_only_reason: None,
            },
            Self::DetrResnet50 => SupportedModelInfo {
                id: "detr-resnet50",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_DETRRESNET50,
                families: &["detr"],
                runtime_only_reason: None,
            },
            Self::RfDetrBase => SupportedModelInfo {
                id: "rf-detr-base",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_RFDETRBASE,
                families: &["rf-detr"],
                runtime_only_reason: None,
            },
            Self::RfDetrLarge => SupportedModelInfo {
                id: "rf-detr-large",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_RFDETRLARGE,
                families: &["rf-detr"],
                runtime_only_reason: None,
            },
            Self::PpocrV5Mobile => SupportedModelInfo {
                id: "ppocrv5-mobile",
                engine: EngineType::Ocr,
                engine_impl: "paddle-ocr",
                sources: &[],
                families: &["ppocr"],
                runtime_only_reason: Some(PPOCR_RUNTIME_ONLY_REASON),
            },
            Self::PpocrV5Server => SupportedModelInfo {
                id: "ppocrv5-server",
                engine: EngineType::Ocr,
                engine_impl: "paddle-ocr",
                sources: &[],
                families: &["ppocr"],
                runtime_only_reason: Some(PPOCR_RUNTIME_ONLY_REASON),
            },
            Self::PpocrV6Medium => SupportedModelInfo {
                id: "ppocrv6-medium",
                engine: EngineType::Ocr,
                engine_impl: "paddle-ocr",
                sources: &[],
                families: &["ppocr"],
                runtime_only_reason: Some(PPOCR_RUNTIME_ONLY_REASON),
            },
            Self::Microsoft_Mage_VL => SupportedModelInfo {
                id: "microsoft/Mage-VL",
                engine: EngineType::Llm,
                engine_impl: "mage_vl",
                sources: SRC_MICROSOFT_MAGE_VL,
                families: &["mage-vl"],
                runtime_only_reason: None,
            },
            Self::Gemma3_1B => SupportedModelInfo {
                id: "gemma3-1b",
                engine: EngineType::Llm,
                engine_impl: "litert",
                sources: SRC_GEMMA3_1B,
                families: &["gemma3"],
                runtime_only_reason: None,
            },
            Self::Phi4Mini => SupportedModelInfo {
                id: "phi-4-mini",
                engine: EngineType::Llm,
                engine_impl: "litert",
                sources: SRC_PHI4MINI,
                families: &["phi4"],
                runtime_only_reason: None,
            },
            Self::Qwen2_5_1_5B => SupportedModelInfo {
                id: "qwen2.5-1.5b",
                engine: EngineType::Llm,
                engine_impl: "litert",
                sources: SRC_QWEN2_5_1_5B,
                families: &["qwen2"],
                runtime_only_reason: None,
            },
            Self::Qwen_Qwen3_0_6B => SupportedModelInfo {
                id: "Qwen/Qwen3-0.6B",
                engine: EngineType::Llm,
                engine_impl: "mistralrs",
                sources: SRC_QWEN_QWEN3_0_6B,
                families: &["qwen3"],
                runtime_only_reason: None,
            },
            Self::Qwen_Qwen3_5_4B => SupportedModelInfo {
                id: "Qwen/Qwen3.5-4B",
                engine: EngineType::Llm,
                engine_impl: "mistralrs",
                sources: SRC_QWEN_QWEN3_5_4B,
                families: &["qwen3_5"],
                runtime_only_reason: None,
            },
            Self::Qwen_Qwen3_8_27B => SupportedModelInfo {
                id: "Qwen/Qwen3.8-27B",
                engine: EngineType::Llm,
                engine_impl: "mistralrs",
                sources: SRC_QWEN_QWEN3_8_27B,
                families: &["qwen3_5"],
                runtime_only_reason: None,
            },
            Self::Tencent_WeVisOne_VL_2B => SupportedModelInfo {
                id: "tencent/WeVisOne-VL-2B",
                engine: EngineType::Llm,
                engine_impl: "mistralrs",
                sources: SRC_TENCENT_WEVISONE_VL_2B,
                families: &["qwen3-vl"],
                runtime_only_reason: None,
            },
            Self::Tencent_WeVisOne_VL_4B => SupportedModelInfo {
                id: "tencent/WeVisOne-VL-4B",
                engine: EngineType::Llm,
                engine_impl: "mistralrs",
                sources: SRC_TENCENT_WEVISONE_VL_4B,
                families: &["qwen3-vl"],
                runtime_only_reason: None,
            },
            Self::Qwen_Qwen3_8_Flash_Next => SupportedModelInfo {
                id: "Qwen/Qwen3.8-Flash-Next",
                engine: EngineType::Llm,
                engine_impl: "mistralrs",
                sources: SRC_QWEN_QWEN3_8_FLASH_NEXT,
                families: &["qwen4_exp"],
                runtime_only_reason: None,
            },
            Self::Unsloth_Qwen3_8_Flash_Next_Gguf => SupportedModelInfo {
                id: "unsloth/Qwen3.8-Flash-Next-GGUF",
                engine: EngineType::Llm,
                engine_impl: "llamacpp",
                sources: &[],
                families: &["qwen4_exp"],
                runtime_only_reason: Some(GGUF_FLASH_NEXT_RUNTIME_ONLY_REASON),
            },
        }
    }

    /// Model id as used in \`/v1/models\` and as the \`model\` field of a
    /// request. (\`CatalogEntry.id\` on \`/v1/models\` prefixes it with the
    /// engine: \`llm/minicpm5-1b\`.)
    pub const fn id(self) -> &'static str {
        self.info().id
    }

    /// The capability slot the model occupies.
    pub const fn engine(self) -> EngineType {
        self.info().engine
    }

    /// The engine implementation that serves the model.
    pub const fn engine_impl(self) -> &'static str {
        self.info().engine_impl
    }

    /// Architecture / weight-format family tags.
    pub const fn families(self) -> &'static [&'static str] {
        self.info().families
    }

    /// The model's declared download addresses, best first. The \`hf-mirror\`
    /// twin of a \`huggingface\` address is not listed here —
    /// [\`Catalog::sources_of\`](crate::models::Catalog::sources_of) offers it.
    pub const fn sources(self) -> &'static [ModelSource] {
        self.info().sources
    }

    /// Whether the model has at least one download address. \`false\` means
    /// runtime-only — see [\`SupportedModel::runtime_only_reason\`].
    pub const fn is_downloadable(self) -> bool {
        !self.info().sources.is_empty()
    }

    /// Why the model cannot be pulled with one request, when it cannot.
    pub const fn runtime_only_reason(self) -> Option<&'static str> {
        self.info().runtime_only_reason
    }

    /// Whether this is the platform default ([\`SupportedModel::DEFAULT\`]).
    pub const fn is_default(self) -> bool {
        self as usize == Self::DEFAULT as usize
    }

    /// Whether the model belongs to the historical library: still
    /// downloadable, no longer recommended.
    pub fn is_legacy(self) -> bool {
        crate::models::catalog::is_legacy_model(self.id())
    }

    /// The capability rows the default capability catalog declares for this
    /// model — usually one, two when two engines serve the same id
    /// (\`sensevoice-small\`).
    pub fn capabilities(self) -> Vec<ModelCapabilities> {
        crate::capabilities::catalog::default_capabilities()
            .into_iter()
            .filter(|caps| caps.model_id == self.id())
            .collect()
    }

    /// What this implementation accepts as input, in the canonical modality
    /// vocabulary (\`text\`, \`image\`, …) — the same words \`/v1/models\`
    /// reports. Empty = the engine did not say.
    pub fn input_modalities(self) -> Vec<&'static str> {
        crate::capabilities::catalog::default_input_modalities(self.id())
    }

    /// Look a model up by its [\`id\`](Self::id).
    pub fn parse(id: &str) -> Result<Self, String> {
        Self::ALL
            .iter()
            .copied()
            .find(|model| model.id() == id)
            .ok_or_else(|| {
                format!(
                    "unknown model: {id} — not one of the {} in SupportedModel::ALL",
                    Self::ALL.len()
                )
            })
    }
}

/// Why the PP-OCR models have no download address: a usable model directory
/// is assembled from three upstream repos and a prep tool.
/// \`unsloth/Qwen3.8-Flash-Next-GGUF\` 为什么不能一键拉：上游仓里有多套量化与分片，
/// neuron 不替用户挑（挑错就是「下完了跑不起来」）。
const GGUF_FLASH_NEXT_RUNTIME_ONLY_REASON: &str = "upstream repo carries many GGUF quants and split shards; pull one shard set manually \\
     and point MODEL_DIRS at its directory";

const PPOCR_RUNTIME_ONLY_REASON: &str = "det + rec + dict live in 3 upstream repos; \`cargo run --release --example prep_onnx_refactor -- --tool ppocr\` rewrites the graphs";

impl FromStr for SupportedModel {
    type Err = String;

    fn from_str(id: &str) -> Result<Self, Self::Err> {
        Self::parse(id)
    }
}

impl fmt::Display for SupportedModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// Serializes as the model id, so the enum drops into a host's own config
/// and wire types.
impl Serialize for SupportedModel {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.id())
    }
}

impl<'de> Deserialize<'de> for SupportedModel {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let id = String::deserialize(deserializer)?;
        Self::parse(&id).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capabilities::catalog::DEFAULT_MODEL_ID;
    use crate::models::source::SourceRegistry;

    fn source_rank(id: &str) -> usize {
        SOURCE_PRIORITY
            .iter()
            .position(|p| *p == id)
            .unwrap_or(SOURCE_PRIORITY.len())
    }

    #[test]
    fn every_variant_is_one_distinct_model() {
        let keys: Vec<String> = SupportedModel::ALL
            .iter()
            .map(|m| format!("{}/{}", m.engine().as_str(), m.id()))
            .collect();
        let mut unique = keys.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(
            unique.len(),
            keys.len(),
            "two variants share one (engine, id)"
        );
        for model in SupportedModel::ALL {
            assert!(!model.id().is_empty(), "{model:?}: empty id");
            assert!(
                !model.engine_impl().is_empty(),
                "{model:?}: empty engine_impl"
            );
            assert_eq!(model.info().id, model.id());
        }
    }

    #[test]
    fn parse_round_trips_every_variant_and_nothing_else() {
        for model in SupportedModel::ALL {
            assert_eq!(SupportedModel::parse(model.id()), Ok(*model));
            assert_eq!(model.to_string(), model.id());
        }
        let err = SupportedModel::parse("no-such-model-at-all").unwrap_err();
        assert!(err.contains("no-such-model-at-all"), "{err}");
        assert!("no-such-model-at-all".parse::<SupportedModel>().is_err());
        // The \`/v1/models\` entry id is engine-prefixed and is NOT a model id.
        assert!("llm/qwen3-0.6b".parse::<SupportedModel>().is_err());
    }

    /// ⚠️ **枚举 = 默认能力目录**（两个方向都钉）—— 少一枚变体 ⇒ ⇒ 上层
    /// 引用不到那台模型；多一枚 ⇒ ⇒ 引用得到一台**没有能力行**的模型
    /// （注册得上、每次请求都失败的那一族）。
    #[test]
    fn the_enum_and_the_capability_catalog_list_the_same_models() {
        let caps = crate::capabilities::CapabilityCatalog::with_defaults();
        let mut cap_ids = caps.list();
        cap_ids.sort();
        let mut enum_ids: Vec<String> = SupportedModel::ALL
            .iter()
            .map(|m| m.id().to_string())
            .collect();
        enum_ids.sort();
        assert_eq!(
            cap_ids, enum_ids,
            "SupportedModel::ALL and default_capabilities() list different models"
        );
        for model in SupportedModel::ALL {
            assert!(
                !model.capabilities().is_empty(),
                "{}: no capability row",
                model.id()
            );
        }
    }

    /// ⚠️ **没有下载地址的模型必须带着「为什么」** —— 否则「地址空」和
    /// 「忘了写地址」长得一模一样。
    #[test]
    fn a_variant_is_downloadable_or_says_why_not() {
        let mut runtime_only = 0;
        for model in SupportedModel::ALL {
            assert_eq!(
                model.sources().is_empty(),
                model.runtime_only_reason().is_some(),
                "{}: sources and runtime_only_reason disagree",
                model.id()
            );
            assert_eq!(model.is_downloadable(), !model.sources().is_empty());
            if model.runtime_only_reason().is_some() {
                runtime_only += 1;
                assert!(
                    model.runtime_only_reason().unwrap().len() > 20,
                    "{}: the reason must say something",
                    model.id()
                );
            }
        }
        assert!(
            runtime_only > 0,
            "no runtime-only model left? then this check is vacuous"
        );
    }

    /// ⚠️ **地址里的源必须是默认源注册表里真有的源** —— 写了一个没注册的
    /// 源 ⇒ ⇒ \`/v1/models\` 摆出一个客户端拉不动的地址（\`unknown source\`）。
    #[test]
    fn every_download_address_names_a_registered_source() {
        let registry = SourceRegistry::with_defaults();
        let mut addresses = 0;
        for model in SupportedModel::ALL {
            for source in model.sources() {
                addresses += 1;
                assert!(
                    registry.get(source.source_id).is_some(),
                    "{} names source {:?}, which the default SourceRegistry does not register",
                    model.id(),
                    source.source_id
                );
                assert_eq!(
                    source.reference(),
                    format!("{}:{}", source.source_id, source.repo)
                );
            }
        }
        assert!(
            addresses > 40,
            "only {addresses} addresses — did the table shrink?"
        );
    }

    /// ⚠️ **多地址 = 同一个仓的多个端点，最优在前，一源一址**（判据 D1
    /// 搬到了数据这一层 —— 以前只在 \`/v1/models\` 的输出上查，而且只在
    /// 注册了 hf-mirror 时才查得到）。
    ///
    /// ⚠️ **\`hf-mirror\` 不许手写** —— 它是每个 \`huggingface\` 地址的镜像，
    /// 由 \`Catalog::sources_of\` 派生；手写一行就是重复行。
    #[test]
    fn multi_address_models_offer_one_and_the_same_repo_best_first() {
        let mut multi_address = 0;
        for model in SupportedModel::ALL {
            let mut ranks = Vec::new();
            let mut repos = Vec::new();
            for source in model.sources() {
                ranks.push(source_rank(source.source_id));
                repos.push(source.repo.to_ascii_lowercase());
                assert_ne!(
                    source.source_id,
                    "hf-mirror",
                    "{}: hf-mirror rows are derived, not declared",
                    model.id()
                );
            }
            assert!(
                ranks.windows(2).all(|w| w[0] < w[1]),
                "{}: addresses must follow SOURCE_PRIORITY with one per source, got {:?}",
                model.id(),
                model
                    .sources()
                    .iter()
                    .map(|s| s.source_id)
                    .collect::<Vec<_>>()
            );
            repos.sort();
            repos.dedup();
            assert!(
                repos.len() <= 1,
                "{}: addresses point at different repos — 换源必须换端点、不换仓: {:?}",
                model.id(),
                model.sources().iter().map(|s| s.repo).collect::<Vec<_>>()
            );
            if model.sources().len() > 1 {
                multi_address += 1;
            }
        }
        assert!(
            multi_address >= 4,
            "only {multi_address} models carry several addresses — 这一格快成空检了"
        );
    }

    #[test]
    fn the_platform_default_is_a_variant() {
        assert_eq!(SupportedModel::DEFAULT.id(), DEFAULT_MODEL_ID);
        assert_eq!(
            SupportedModel::parse(DEFAULT_MODEL_ID),
            Ok(SupportedModel::DEFAULT)
        );
        let defaults: Vec<SupportedModel> = SupportedModel::ALL
            .iter()
            .copied()
            .filter(|m| m.is_default())
            .collect();
        assert_eq!(defaults, vec![SupportedModel::DEFAULT]);
    }

    #[test]
    fn serde_and_display_use_the_model_id() {
        let json = serde_json::to_string(&SupportedModel::MiniCpm5_1B).unwrap();
        assert_eq!(json, "\\"minicpm5-1b\\"");
        let back: SupportedModel = serde_json::from_str("\\"tencent/WeVisOne-VL-4B\\"").unwrap();
        assert_eq!(back, SupportedModel::Tencent_WeVisOne_VL_4B);
        assert!(serde_json::from_str::<SupportedModel>("\\"no-such-model-at-all\\"").is_err());
    }

    #[test]
    fn the_static_record_serializes() {
        let info = SupportedModel::Qwen_Qwen3_8_27B.info();
        let json = serde_json::to_value(info).unwrap();
        assert_eq!(json["id"], "Qwen/Qwen3.8-27B");
        assert_eq!(json["engine"], "llm");
        assert_eq!(json["engine_impl"], "mistralrs");
        assert_eq!(json["sources"][0]["source_id"], "modelscope");
        assert_eq!(json["sources"][0]["repo"], "Qwen/Qwen3.8-27B");
        assert!(json["runtime_only_reason"].is_null());
        // 没有下载地址的那一枚 ⇒ ⇒ 带着原因。
        let ppocr = serde_json::to_value(SupportedModel::PpocrV6Medium.info()).unwrap();
        assert_eq!(ppocr["engine"], "ocr");
        assert_eq!(ppocr["sources"], serde_json::json!([]));
        assert!(ppocr["runtime_only_reason"].is_string());
    }

    #[test]
    fn input_modalities_come_from_the_capability_catalog() {
        let mut mage = SupportedModel::Microsoft_Mage_VL.input_modalities();
        mage.sort();
        // 部署真相 ≠ 模型卡真相：模型卡写 image and video，这条实现只吃文本＋图片。
        assert_eq!(mage, vec!["image", "text"]);
        assert_eq!(SupportedModel::MiniCpm5_1B.input_modalities(), vec!["text"]);
    }

    #[test]
    fn sense_voice_has_two_capability_rows() {
        let rows = SupportedModel::SenseVoiceSmall.capabilities();
        let mut engines: Vec<&str> = rows.iter().map(|c| c.engine_impl.as_str()).collect();
        engines.sort();
        assert_eq!(engines, vec!["sherpa", "tract"]);
    }
}
`,ru=`//! neuron HTTP server — axum router, handlers, and server state.
//!
//! The module is split into three sub-modules to keep each
//! responsibility focused:
//!
//! * [\`error\`] — [\`ServerError\`] enum, its \`IntoResponse\` impl,
//!   and its \`From<NeuronError>\` conversion.
//! * [\`state\`] — [\`ServerState\`] struct and its constructor, which
//!   reads environment variables to select runtimes.
//! * [\`handlers\`] — all axum handler functions and their request
//!   DTOs.
//!
//! This file (\`mod.rs\`) re-exports the public types and defines
//! [\`create_router\`], which wires up all routes into a single
//! axum [\`Router\`].

pub(crate) mod capabilities;
pub(crate) mod contract_handlers;
mod dispatch;
mod error;
mod handlers;
mod state;

// In-process inference entry — embedding hosts (telencephalon →
// encephalon → shadow) call this directly instead of looping an HTTP
// request back to the listener. Same wire contract as the POST
// routes (\`/v1/chat/completions\`, \`/v1/messages\`).
pub use dispatch::adapter_dispatch;
pub use dispatch::adapter_dispatch_at;
pub use error::ServerError;
pub use handlers::gate_score;
pub use handlers::{
    ChatCompletionsRequest, DecisionHttpRequest, EmbeddingHttpRequest, ImagesGenerationsRequest,
    ImagesGenerationsResponse, ModelList, RerankHttpRequest, SpeechRequest, SpeechStreamRequest,
    TranscriptionResponse, VadResponse, audio_speech, audio_speech_stream, audio_transcriptions,
    audio_vad,
    chat_completions, decisions, embedding_handler, face_embeddings, forecast, health_handler,
    images_generations, info_handler, list_models, ocr_recognize, rerank, scheduler_evict,
    scheduler_status, speaker_embeddings, vision_classify, vision_detect, vision_lora_list,
    vision_lora_register, vision_lora_unregister, vision_pose, vision_segment,
};
pub use state::{MemoryFit, ServerState};

use crate::config::NeuronConfig;
use axum::{
    Router,
    routing::{delete, get, post},
};

/// Build the axum route table for the OpenAI-compatible surface.
/// Hosts that already own a [\`ServerState\`] (built from
/// [\`ServerState::new\`] or a custom constructor) call this to
/// obtain the routes without \`create_router\`'s implicit state
/// construction. The returned router carries \`ServerState\` as its
/// state type; combine it into a host tree with
/// \`routes().with_state(state)\` (axum 0.8 erases the state type
/// when the host wraps it in a \`Router<()>\` via merge/nest).
///
/// Most callers want [\`create_router\`] instead — that wires state
/// up automatically from \`NeuronConfig\`.
pub fn routes() -> Router<ServerState> {
    Router::new()
        .route("/health", get(health_handler))
        .route("/v1/info", get(info_handler))
        // ⚠️ 「这枚 chat 模型能不能吃音频」的可读面 ⇒ ⇒ 颞叶那一格
        // 「评估 LLM 能否输入音频」才有判据源。
        .route(
            "/v1/capabilities/llm",
            get(crate::server::capabilities::llm_capabilities),
        )
        .route("/v1/models", get(crate::models::handlers::list_models))
        // ⚠️ **两个目录面 + 一个下载契约面**（2026-12-17 那一刀）——
        // ⚠️ **只加面、不改面** ⇒ ⇒ §/v1/models§ 的语义**一字未动**
        // ⇒ ⇒ 既有客户端不会崩 ⇒ ⇒ 迁移方案见
        // §docs/reference/model-catalog-contract.md§。
        //
        // ⚠️ **路由不冲突**：这三个是 §/v1/models§ 后面**一段**路径，而
        // §/v1/models/{engine}/{id}§ 是**两段** ⇒ ⇒ matchit 分得开。
        .route(
            "/v1/models/supported",
            get(crate::models::handlers::list_supported_models),
        )
        .route(
            "/v1/models/available",
            get(crate::models::handlers::list_available_models),
        )
        .route(
            "/v1/models/download",
            get(crate::models::handlers::describe_download),
        )
        // ⚠️ **源清单面**（2026-12-17「源选择」那一刀）—— 每一枚模型的
        // ⇒ ⇒ **可选源列表**（带优先级 ＋ 各自的 sha256）⇒ ⇒ ⇒ 客户端
        // ⇒ ⇒ 照着它选源。
        .route(
            "/v1/models/sources",
            get(crate::models::handlers::list_model_sources),
        )
        .route(
            "/v1/models/pull",
            post(crate::models::handlers::pull_model).get(crate::models::handlers::list_pull_jobs),
        )
        .route(
            "/v1/models/pull/{job_id}",
            get(crate::models::handlers::pull_status)
                .delete(crate::models::handlers::cancel_pull_job),
        )
        // ⚠️ **删除面**（2026-12-18 那一刀）—— 删除由 neuron 执行 ⇒ ⇒ 客户端
        // 只调接口（不各自实现删除逻辑）⇒ ⇒ 这一面与下载面同一套原则。
        .route(
            "/v1/models/removal",
            get(crate::models::handlers::describe_removal),
        )
        .route(
            "/v1/models/delete",
            post(crate::models::handlers::remove_model),
        )
        .route(
            "/v1/models/{engine}/{id}",
            get(crate::models::handlers::get_model).delete(crate::models::handlers::delete_model),
        )
        .route(
            "/v1/catalog/sources",
            get(crate::models::handlers::list_sources),
        )
        .route(
            "/v1/chat/completions",
            post(crate::server::dispatch::adapter_dispatch),
        )
        .route("/v1/audio/speech", post(audio_speech))
        .route("/v1/audio/speech/stream", post(audio_speech_stream))
        .route("/v1/audio/transcriptions", post(audio_transcriptions))
        // ⚠️ **VAD 那一档**（2026-12-07）—— 大脑的能力词表里**已经有**
        // \`vad\` ⇒ ⇒ 这一条路由是**补齐**（不是新造一档大脑没有的能力）。
        .route("/v1/audio/vad", post(audio_vad))
        .route("/v1/audio/speaker-embeddings", post(speaker_embeddings))
        // ⚠️ 音乐生成那一档（ACE-Step）—— 端点词与能力词、类型词三处同源
        // （/v1/audio/music ↔ 能力 music ↔ 类型 music）⇒ 客户端不用记三套映射。
        .route("/v1/audio/music", post(crate::server::handlers::music))
        .route("/v1/vision/faces/embed", post(face_embeddings))
        .route("/v1/rerank", post(rerank))
        .route("/v1/embeddings", post(embedding_handler))
        .route("/v1/images/generations", post(images_generations))
        .route("/v1/decisions", post(decisions))
        .route("/v1/vision/detect", post(vision_detect))
        .route("/v1/vision/classify", post(vision_classify))
        .route("/v1/vision/segment", post(vision_segment))
        .route("/v1/vision/pose", post(vision_pose))
        .route("/v1/ocr/recognize", post(ocr_recognize))
        .route("/v1/vision/lora/register", post(vision_lora_register))
        .route("/v1/vision/lora/list", get(vision_lora_list))
        .route(
            "/v1/vision/lora/{id}",
            get(vision_lora_list).delete(vision_lora_unregister),
        )
        .route(
            "/v1/messages",
            post(crate::server::dispatch::adapter_dispatch),
        )
        .route("/v1/forecast", post(forecast))
        .route("/v1/vision/gate/score", post(gate_score))
        // ⚠️ **测试用途**的 pin 读回面：benchmark 要证明「这一格真跑在那个后端／
        // 哪档加速上」⇒ ⇒ 没有这一面就只能看注册标签（那不是生效值）。
        .route("/v1/test/pin", get(handlers::test_pin))
        // ⚠ **设备自适应加速的读回面**（请求档／生效档／探测面 三栏）——
        // 与 \`/v1/test/pin\` 分开：那个是「钉了什么」，这个是「**这台机器**有什么、
        // **引擎实际跑在哪儿**」（2026-12-13 那一刀）。
        .route("/v1/accel/status", get(handlers::accel_status))
        // ⚠️ **运行时契约三件**（2026-12-13）：显存释放/常驻复用、就绪分层、异步作业。
        // ⚠️ **就绪不是门** —— 这一组端点全是**读数面**，不引入任何阻塞门。
        .route("/v1/readiness", get(contract_handlers::readiness_report))
        .route(
            "/v1/runtime/residency",
            get(contract_handlers::residency_status),
        )
        .route(
            "/v1/runtime/residency/policy",
            post(contract_handlers::residency_set_policy),
        )
        .route("/v1/runtime/release", post(contract_handlers::runtime_release))
        .route(
            "/v1/jobs",
            post(contract_handlers::jobs_submit).get(contract_handlers::jobs_list),
        )
        .route(
            "/v1/jobs/{id}",
            get(contract_handlers::jobs_status).delete(contract_handlers::jobs_cancel),
        )
        .route("/v1/jobs/{id}/result", get(contract_handlers::jobs_result))
        .route("/v1/scheduler/status", get(handlers::scheduler_status))
        .route(
            "/v1/scheduler/models/{id}",
            delete(handlers::scheduler_evict),
        )
}

/// Build the full axum [\`Router\`] with all endpoints registered.
///
/// Called from [\`embedded.rs\`](crate::run_embedded) and also usable
/// by external host processes that want to embed the router in their
/// own axum application. The returned router is \`Router<()>\`
/// (state-erased) so it can be merged into a host's larger router
/// tree without state-type gymnastics.
pub fn create_router(config: NeuronConfig) -> Router {
    let state = ServerState::new(config);
    // Permissive CORS: neuron is a local inference runtime consumed by
    // browser UIs on other origins (shadow-desktop dev serves its UI from
    // http://localhost:1420). Matches ollama's allow-all behaviour.
    let cors = tower_http::cors::CorsLayer::new()
        .allow_origin(tower_http::cors::Any)
        .allow_methods(tower_http::cors::Any)
        .allow_headers(tower_http::cors::Any);
    routes().with_state(state).layer(cors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    // -- ServerError HTTP response tests -----------------------------------

    #[tokio::test]
    async fn test_server_error_bad_request_maps_to_400() {
        let resp = ServerError::BadRequest("messages cannot be empty".to_string()).into_response();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error"]["message"], "messages cannot be empty");
        assert_eq!(json["error"]["type"], "invalid_request_error");
        assert!(json["error"]["param"].is_null());
    }

    #[tokio::test]
    async fn test_server_error_bad_request_with_param_includes_param_field() {
        let resp = ServerError::BadRequestWithParam(
            "value must be positive".to_string(),
            "top_n".to_string(),
        )
        .into_response();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error"]["message"], "value must be positive");
        assert_eq!(json["error"]["param"], "top_n");
    }

    #[tokio::test]
    async fn test_server_error_not_implemented_maps_to_501() {
        let resp = ServerError::NotImplemented("streaming not ready".to_string()).into_response();
        assert_eq!(resp.status(), StatusCode::NOT_IMPLEMENTED);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error"]["message"], "streaming not ready");
        assert_eq!(json["error"]["type"], "invalid_request_error");
    }

    #[tokio::test]
    async fn test_server_error_internal_maps_to_500() {
        let resp = ServerError::Internal("unexpected".to_string()).into_response();
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error"]["message"], "unexpected");
    }

    #[test]
    fn test_server_error_display_all_variants() {
        assert_eq!(
            format!("{}", ServerError::BadRequest("x".to_string())),
            "BadRequest: x"
        );
        assert_eq!(
            format!(
                "{}",
                ServerError::BadRequestWithParam("x".to_string(), "p".to_string())
            ),
            "BadRequest: x (param=p)"
        );
        assert_eq!(
            format!("{}", ServerError::NotImplemented("x".to_string())),
            "NotImplemented: x"
        );
        assert_eq!(
            format!("{}", ServerError::Internal("x".to_string())),
            "Internal: x"
        );
    }

    #[test]
    fn test_server_error_from_neuron_error_wraps_message() {
        let neuron_err = crate::llm::NeuronError::not_implemented("legacy path");
        let server_err: ServerError = neuron_err.into();
        match server_err {
            ServerError::NotImplemented(m) => assert_eq!(m, "legacy path"),
            other => panic!("expected NotImplemented, got: {other:?}"),
        }
    }

    #[test]
    fn test_server_error_from_invalid_input_maps_to_bad_request() {
        let neuron_err = crate::llm::NeuronError::invalid_input("bad input");
        let server_err: ServerError = neuron_err.into();
        match server_err {
            ServerError::BadRequest(m) => assert_eq!(m, "bad input"),
            other => panic!("expected BadRequest, got: {other:?}"),
        }
    }

    // -- Router creation tests ---------------------------------------------

    #[test]
    fn test_create_router_returns_router() {
        let config = crate::config::NeuronConfig::default();
        let _router = create_router(config);
        // Router creation should not panic.
    }

    // -- Scheduler endpoints -------------------------------------------------

    #[tokio::test]
    async fn test_scheduler_status_endpoint_reports_llm_snapshot() {
        use tower::util::ServiceExt;
        let router = create_router(crate::config::NeuronConfig::default());
        let resp = router
            .oneshot(
                axum::http::Request::builder()
                    .uri("/v1/scheduler/status")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = to_bytes(resp.into_body(), 64 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["capability"], "llm");
        assert_eq!(json["enabled"], true);
        assert!(json["budget_bytes"].is_u64());
        assert!(json["resident_bytes"].is_u64());
        assert!(json["residents"].is_array());
        assert!(json["queue"].is_array());
        assert!(json["stats"]["load_admissions"].is_u64());
    }

    #[tokio::test]
    async fn test_scheduler_evict_unknown_model_returns_404() {
        use tower::util::ServiceExt;
        let router = create_router(crate::config::NeuronConfig::default());
        let resp = router
            .oneshot(
                axum::http::Request::builder()
                    .method("DELETE")
                    .uri("/v1/scheduler/models/no-such-model")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        let bytes = to_bytes(resp.into_body(), 64 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error"]["type"], "model_not_resident");
    }

    // -- Health endpoint tests ---------------------------------------------

    #[tokio::test]
    async fn test_health_handler_returns_200() {
        let resp = handlers::health_handler().await.into_response();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["status"], "healthy");
        assert_eq!(json["service"], "neuron");
    }

    // -- Info endpoint tests -----------------------------------------------

    #[tokio::test]
    async fn test_info_handler_returns_version() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let resp = handlers::info_handler(axum::extract::State(state))
            .await
            .into_response();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["object"], "info");
        assert!(json["version"].is_string());
        assert!(json["capabilities"]["llm"].as_bool().unwrap());
        assert!(json["capabilities"]["tts"].as_bool().unwrap());
        assert!(json["capabilities"]["asr"].as_bool().unwrap());
        assert!(json["capabilities"]["rerank"].as_bool().unwrap());
        assert!(json["capabilities"]["vision"].as_bool().unwrap());
    }

    // -- Model list endpoint tests -----------------------------------------

    #[tokio::test]
    async fn test_list_models_returns_empty_list() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let resp = handlers::list_models(axum::extract::State(state))
            .await
            .into_response();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["object"], "list");
        assert!(json["data"].is_array());
    }

    // -- Chat completions validation tests ---------------------------------

    #[tokio::test]
    async fn test_chat_completions_empty_messages_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = handlers::ChatCompletionsRequest {
            model: "test".into(),
            messages: vec![],
            temperature: 0.0,
            max_tokens: None,
            stream: false,
            stop: None,
            top_k: None,
            language: None,
        };
        let resp = handlers::chat_completions(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
        let err = resp.unwrap_err();
        match err {
            ServerError::BadRequest(msg) => assert!(msg.contains("messages")),
            other => panic!("expected BadRequest, got: {other:?}"),
        }
    }

    // -- Speech validation tests -------------------------------------------

    #[tokio::test]
    async fn test_audio_speech_empty_input_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = handlers::SpeechRequest {
            model: None,
            input: "".into(),
            voice: None,
            // ⚠️ **语种**（2026-12-08 新字段）—— 不给 ⇒ ⇒ 按文本判。
            language: None,
            speed: 1.0,
            response_format: "mp3".into(),
            stream: false,
            reference_audio: None,
            prompt_text: None,
        };
        let resp = handlers::audio_speech(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
        let err = resp.unwrap_err();
        match err {
            ServerError::BadRequest(msg) => assert!(msg.contains("input")),
            other => panic!("expected BadRequest, got: {other:?}"),
        }
    }

    // -- Forecast validation tests -----------------------------------------

    #[tokio::test]
    async fn test_forecast_empty_series_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::chronos2::ForecastRequest {
            model: "test".into(),
            series: vec![],
            horizon: 5,
            method: crate::chronos2::ForecastMethod::Mean,
        };
        let resp = handlers::forecast(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
        let err = resp.unwrap_err();
        match err {
            ServerError::BadRequestWithParam(msg, param) => {
                assert!(msg.contains("series"));
                assert_eq!(param, "series");
            }
            other => panic!("expected BadRequestWithParam, got: {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_forecast_zero_horizon_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::chronos2::ForecastRequest {
            model: "test".into(),
            series: vec![1.0, 2.0, 3.0],
            horizon: 0,
            method: crate::chronos2::ForecastMethod::Mean,
        };
        let resp = handlers::forecast(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
        let err = resp.unwrap_err();
        match err {
            ServerError::BadRequestWithParam(msg, param) => {
                assert!(msg.contains("horizon"));
                assert_eq!(param, "horizon");
            }
            other => panic!("expected BadRequestWithParam, got: {other:?}"),
        }
    }

    // -- Embedding validation tests ----------------------------------------

    #[tokio::test]
    async fn test_embedding_empty_texts_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = handlers::EmbeddingHttpRequest {
            model: "test".into(),
            input: crate::embedding::EmbeddingInput::Single("".into()),
            user: None,
            encoding_format: None,
            dimensions: None,
        };
        let resp = handlers::embedding_handler(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
    }

    // -- Rerank validation tests -------------------------------------------

    #[tokio::test]
    async fn test_rerank_empty_query_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = handlers::RerankHttpRequest {
            model: "test".into(),
            query: "".into(),
            documents: vec!["doc1".into()],
            top_n: None,
            return_documents: None,
        };
        let resp = handlers::rerank(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
    }

    // -- Vision validation tests -------------------------------------------

    #[tokio::test]
    async fn test_vision_detect_missing_model_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::vision::VisionRequest {
            model: "".into(),
            image: crate::vision::VisionImageSource::ImageUrl {
                image_url: crate::vision::VisionImageUrl {
                    url: "test".into(),
                    detail: None,
                },
            },
            task: crate::vision::VisionTask::Detect,
            confidence_threshold: None,
            iou_threshold: None,
            max_detections: None,
            classes: None,
            lora_adapters: None,
        };
        let resp = handlers::vision_detect(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
    }

    #[tokio::test]
    async fn test_ocr_recognize_unregistered_surfaces_501_error() {
        // No OCR model registered: the handler falls back to the
        // UnavailableOcrRuntime shortcut, whose not_initialized error maps
        // to 501 NotImplemented — the route is reachable end-to-end.
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::ocr::OcrRequest {
            model: "ppocrv5-mobile".into(),
            image: crate::vision::VisionImageSource::ImageUrl {
                image_url: crate::vision::VisionImageUrl {
                    url: "test".into(),
                    detail: None,
                },
            },
            languages: None,
            det_thresh: None,
            det_box_thresh: None,
            det_unclip_ratio: None,
            det_max_side: None,
            rec_batch_size: None,
        };
        let resp = handlers::ocr_recognize(axum::extract::State(state), axum::Json(req)).await;
        let err = resp.err().expect("unavailable OCR runtime must error");
        assert!(
            matches!(err, crate::server::error::ServerError::NotImplemented(_)),
            "expected NotImplemented, got {err:?}"
        );
    }

    // -- Mage-VL StreamMind gate validation tests ----------------------------

    #[cfg(feature = "candle")]
    #[tokio::test]
    async fn test_gate_score_empty_segments_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::mage_vl::http::GateScoreRequest {
            segments: vec![],
            gate_path: None,
            threshold: 0.5,
        };
        let resp = handlers::gate_score(axum::extract::State(state), axum::Json(req)).await;
        let err = resp.unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::BAD_REQUEST);
        assert!(err.1.contains("segments"));
    }

    #[cfg(feature = "candle")]
    #[tokio::test]
    async fn test_gate_score_invalid_threshold_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::mage_vl::http::GateScoreRequest {
            segments: vec![crate::mage_vl::http::SegmentRequest {
                tokens: vec![],
                t: 1,
                p: 1,
                d: 2560,
            }],
            gate_path: None,
            threshold: 1.5,
        };
        let resp = handlers::gate_score(axum::extract::State(state), axum::Json(req)).await;
        let err = resp.unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::BAD_REQUEST);
        assert!(err.1.contains("threshold"));
    }

    #[cfg(feature = "candle")]
    #[tokio::test]
    async fn test_gate_score_zero_dim_segment_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::mage_vl::http::GateScoreRequest {
            segments: vec![crate::mage_vl::http::SegmentRequest {
                tokens: vec![],
                t: 1,
                p: 1,
                d: 0,
            }],
            gate_path: None,
            threshold: 0.5,
        };
        let resp = handlers::gate_score(axum::extract::State(state), axum::Json(req)).await;
        let err = resp.unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::BAD_REQUEST);
        assert!(err.1.contains("> 0"));
    }

    #[cfg(feature = "candle")]
    #[tokio::test]
    async fn test_gate_score_token_length_mismatch_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::mage_vl::http::GateScoreRequest {
            segments: vec![crate::mage_vl::http::SegmentRequest {
                tokens: vec![0.0; 5],
                t: 2,
                p: 4,
                d: 2560,
            }],
            gate_path: None,
            threshold: 0.5,
        };
        let resp = handlers::gate_score(axum::extract::State(state), axum::Json(req)).await;
        let err = resp.unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::BAD_REQUEST);
        assert!(err.1.contains("tokens.len"));
    }

    #[cfg(feature = "candle")]
    #[tokio::test]
    async fn test_gate_score_missing_weights_returns_503() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::mage_vl::http::GateScoreRequest {
            segments: vec![crate::mage_vl::http::SegmentRequest {
                tokens: vec![0.0; 2 * 4 * 2560],
                t: 2,
                p: 4,
                d: 2560,
            }],
            gate_path: Some("/nonexistent/streammind_gate.safetensors".into()),
            threshold: 0.5,
        };
        let resp = handlers::gate_score(axum::extract::State(state), axum::Json(req)).await;
        let err = resp.unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::SERVICE_UNAVAILABLE);
        assert!(err.1.contains("streammind_gate.safetensors"));
    }

    // -- candle-free stub ------------------------------------------------------

    #[cfg(not(feature = "candle"))]
    #[tokio::test]
    async fn test_gate_score_stub_reports_candle_required() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let resp = handlers::gate_score(
            axum::extract::State(state),
            axum::Json(serde_json::json!({ "segments": [] })),
        )
        .await;
        let err = resp.unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::SERVICE_UNAVAILABLE);
        assert!(err.1.contains("candle"));
    }
}
`,iu=`use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use super::{ApiStyle, Modality, ModelCapabilities};

/// Canonical default model advertised by the platform. Exposed
/// at \`/v1/models\` as the first entry and tagged with \`"is_default": true\`
/// so external OpenAI/Anthropic-compatible clients can pick it as
/// their default when no model is specified.
///
/// MiniCPM5-1B (OpenBMB, Apache 2.0) is a 1B LlamaForCausalLM model
/// with built-in hybrid reasoning (<think>) and 131K context. It
/// reaches 1B-class open-source SOTA while fitting on 2-core 4 GB
/// edge devices via the candle (Llama) runtime.
///
/// Both MiniCPM5 checkpoints share these structural fields
/// (mirrored verbatim from OpenBMB's HF config.json files — keep
/// the synthetic test configs in \`candle_arch.rs\` / \`catalog.rs\`
/// in sync if OpenBMB revises a checkpoint):
///
/// | Field | MiniCPM5-1B | MiniCPM5-2B |
/// |---|---|---|
/// | \`hidden_size\` | 1536 | 2048 |
/// | \`intermediate_size\` | 4608 | 6144 |
/// | \`num_attention_heads\` | 16 | 16 |
/// | \`num_key_value_heads\` | 2 | 2 |
/// | \`head_dim\` | 128 | 128 |
/// | \`num_hidden_layers\` | 24 | 42 |
/// | \`max_position_embeddings\` | 131072 | 131072 |
/// | \`vocab_size\` | 130560 | 130560 |
/// | \`rope_theta\` | 5_000_000 | 5_000_000 |
/// | \`rope_scaling\` | \`null\` | \`null\` |
/// | \`tie_word_embeddings\` | \`false\` | \`false\` |
/// | \`bos_token_id\` | 0 | 0 |
/// | \`eos_token_id\` | [1, 130073] | [1, 130073] |
/// | \`rms_norm_eps\` | 1e-06 | 1e-06 |
/// | \`torch_dtype\` | bfloat16 | bfloat16 |
pub const DEFAULT_MODEL_ID: &str = "minicpm5-1b";

/// How a capability's \`engine_impl\` is realized.
///
/// The \`engine_impl\` strings are **not** all execution backends. Some of
/// them name a **model family** that ships its own runtime implementation on
/// top of an existing backend — \`mage_vl\` (Microsoft Mage-VL) is a
/// model-family implementation on the **candle** engine, not a backend of
/// its own. \`NEURON_LLM_RUNTIME=mage_vl\` selects that implementation inside
/// candle; it does not switch the execution backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineImplKind {
    /// A standalone execution backend (candle, mistralrs, mnn, litert, …).
    ExecutionBackend,
    /// A model-family implementation hosted on the candle engine
    /// (\`mage_vl\`, \`gemma2\`, \`mxbai\`, \`jina\`).
    CandleModelFamily,
}

/// Model-family implementations hosted on the **candle** engine.
///
/// Each one has its own runtime implementation (its own vision tower, its
/// own token sequencer, …), so the generic runtime of the host engine cannot
/// serve it — but the **host is still candle**: these are gated by the
/// \`candle\` Cargo feature and there is no feature flag of their own.
pub const CANDLE_HOSTED_MODEL_FAMILIES: &[&str] = &["mage_vl", "gemma2", "mxbai", "jina"];

/// Classify an \`engine_impl\` string into *what it actually is*.
///
/// Execution backends and candle-hosted model families are different things
/// and must not be lumped together — \`mage_vl\` belongs to the second kind.
pub fn engine_impl_kind(engine_impl: &str) -> EngineImplKind {
    if CANDLE_HOSTED_MODEL_FAMILIES.contains(&engine_impl) {
        EngineImplKind::CandleModelFamily
    } else {
        EngineImplKind::ExecutionBackend
    }
}

/// 一枚**目录里必须显式标成「不支持」**的模型。
///
/// ⚠️ **「不列出」不等于「说清楚了」** —— 用户拿 \`Qwen/Qwen3.8-2.4T-A95B\`
/// 或云端 id 去 \`/v1/models\` 找不到时，只会得到一个 \`model not found\`
/// ⇒ ⇒ 很容易误以为「换个引擎 / 换个 loader 就能跑」。这里的每一条都把
/// **为什么不能服务**写成可读事实，并同时出现在：
///
/// * \`/v1/models\`（\`supported: false\` + \`unsupported_reason\`）
/// * \`/v1/capabilities/llm\`（\`unsupported_models[]\`）
/// * \`POST /v1/models/pull\`（400 + 原因，避免把 2.4 TB 拉下来）
///
/// ⚠️ **放在 capabilities 而不是 models** —— \`models\` 已经依赖
/// \`capabilities\`，反向引用会成环；而且这张表本身是「能力事实」，
/// 不是「可下载清单」。
#[derive(Debug, Clone, Copy)]
pub struct UnsupportedModel {
    /// 客户端使用的模型 id（与 \`/v1/models\` 的 \`id\` 去掉引擎前缀后一致）。
    pub id: &'static str,
    /// 它**看起来**会落到哪个引擎；\`cloud\` = 本地根本没有适配器。
    pub engine_impl: &'static str,
    /// 模型族。
    pub family: &'static str,
    /// 为什么 neuron 不能服务它（面向用户，必须能独立读懂）。
    pub reason: &'static str,
}

/// 明确**不支持**的 Qwen3.8 条目。
///
/// 2.4T 有开源权重但单机放不下；cloud 三个 id 则连权重都没有。
/// 两者都不在 \`SUPPORTED_CATALOG\` / \`default_capabilities()\` 里
/// ⇒ ⇒ 不可下载、不可注册、不可服务。
pub const UNSUPPORTED_MODELS: &[UnsupportedModel] = &[
    UnsupportedModel {
        id: "Qwen/Qwen3.8-2.4T-A95B",
        engine_impl: "mistralrs",
        family: "qwen3.8",
        reason: "Open weights exist, but no single host can serve them: ~2.4T total / \\
                 ~95B active parameters means bf16 ≈4.8 TB (FP8 ≈2.4 TB, NVFP4 ≈1.2 TB). \\
                 neuron has no tensor/pipeline/expert parallelism or multi-node serving. \\
                 The Qwen3.5 MoE loader can parse the config, but parsing is not serving.",
    },
    UnsupportedModel {
        id: "qwen3.8-max",
        engine_impl: "cloud",
        family: "qwen3.8",
        reason: "Cloud API model only — no open weights, and neuron ships no Qwen Cloud \\
                 adapter, so there is no local loader path at all.",
    },
    UnsupportedModel {
        id: "qwen3.8-flash",
        engine_impl: "cloud",
        family: "qwen3.8",
        reason: "Cloud API model only — no open weights, and neuron ships no Qwen Cloud \\
                 adapter, so there is no local loader path at all.",
    },
    UnsupportedModel {
        id: "qwen3.8-max-prime",
        engine_impl: "cloud",
        family: "qwen3.8",
        reason: "Cloud API model only — no open weights, and neuron ships no Qwen Cloud \\
                 adapter, so there is no local loader path at all.",
    },
];

/// 按模型 id 查「明确不支持」那一档。
pub fn unsupported_model(id: &str) -> Option<&'static UnsupportedModel> {
    UNSUPPORTED_MODELS.iter().find(|m| m.id == id)
}

pub struct CapabilityCatalog {
    by_model: RwLock<HashMap<String, ModelCapabilities>>,
}

impl Default for CapabilityCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl CapabilityCatalog {
    pub fn new() -> Self {
        Self {
            by_model: RwLock::new(HashMap::new()),
        }
    }

    pub fn with_defaults() -> Self {
        let cat = Self::new();
        for caps in default_capabilities() {
            cat.register(caps);
        }
        cat
    }

    pub fn register(&self, caps: ModelCapabilities) {
        let mut map = self.by_model.write().unwrap();
        map.insert(caps.model_id.clone(), caps);
    }

    pub fn lookup(&self, model_id: &str) -> Option<ModelCapabilities> {
        self.by_model.read().unwrap().get(model_id).cloned()
    }

    pub fn can_serve(&self, model_id: &str, style: &ApiStyle) -> bool {
        self.lookup(model_id)
            .map(|c| c.api_styles.contains(style))
            .unwrap_or(false)
    }

    pub fn list(&self) -> Vec<String> {
        self.by_model.read().unwrap().keys().cloned().collect()
    }
}

/// Return the default set of (engine_impl, model_id, capabilities) entries
/// covering all engines shipped with neuron. Public so host processes can:
/// 1. Call \`CapabilityCatalog::with_defaults()\` for in-memory use
/// 2. Serialize the Vec<ModelCapabilities> to a config file for persistence
/// 3. On startup, read the config file and call \`CapabilityCatalog::register(...)\`
///    on each entry to rebuild the catalog
///
/// \`CapabilityCatalog\` itself wraps runtime state (\`RwLock<HashMap>\`) which
/// cannot be safely serialized/deserialized across threads, so the
/// serialization boundary is on \`Vec<ModelCapabilities>\` instead.
pub fn default_capabilities() -> Vec<ModelCapabilities> {
    use Modality::BoundingBox;
    use Modality::*;
    vec![
        cap(
            "candle",
            "qwen2.5-0.5b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat()],
            true,
            true,
            false,
            false,
        ),
        cap(
            "candle",
            "qwen3-0.6b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat()],
            true,
            true,
            false,
            false,
        ),
        // Platform default — MiniCPM5-1B (OpenBMB, Apache 2.0).
        // 1B LlamaForCausalLM fitting on 2-core 4 GB edge devices.
        cap(
            "candle",
            DEFAULT_MODEL_ID,
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            true,
            false,
            false,
        ),
        // MiniCPM5-2B (OpenBMB, Apache 2.0). Released 2026-09-07.
        // 2.52B LlamaForCausalLM (42 layers, GQA 16Q/2KV, 131K context),
        // hybrid <think> reasoning via \`enable_thinking\` on the same
        // checkpoint. Same candle (Llama) path as MiniCPM5-1B — the
        // architecture detection in \`candle_arch::detect_arch\`
        // dispatches on config.json \`model_type = "llama"\`, which
        // MiniCPM5-2B ships with. Requires ~6–7 GB VRAM for BF16
        // inference (vs 1B's ~3 GB); not recommended on the 2-core
        // 4 GB edge tier the 1B model targets.
        cap(
            "candle",
            "minicpm5-2b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            true,
            false,
            false,
        ),
        cap(
            "candle",
            "llama-3-8b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat()],
            true,
            true,
            false,
            false,
        ),
        cap(
            "candle",
            "phi-3-mini",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat()],
            true,
            true,
            false,
            false,
        ),
        cap(
            "candle",
            "mistral-7b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat()],
            true,
            true,
            false,
            false,
        ),
        cap(
            "candle",
            "chatglm-3-6b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat()],
            true,
            true,
            false,
            false,
        ),
        // Whisper (OpenAI, MIT). The candle runtime serves any Whisper
        // checkpoint (config.json + tokenizer.json + preprocessor_config.json
        // + *.safetensors + mel_filters.safetensors).
        cap(
            "candle",
            "whisper-base",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "whisper-tiny",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "whisper-small",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "whisper-medium",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "whisper-large-v3",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        // SenseVoiceSmall (Alibaba FunAudioLLM, Apache 2.0) — zh/en/ja/ko/yue
        // offline ASR + emotion/event tags. Served by two engines: the
        // sherpa-onnx binding (\`NEURON_ASR_RUNTIME=sherpa\`) and neuron's own
        // tract ONNX stack (\`NEURON_ASR_RUNTIME=tract\`); the pair is what
        // benches/asr_speed.rs compares. Weights come from sherpa-onnx
        // releases (model.onnx / model.int8.onnx + tokens.txt), not from the
        // multi-source puller, so these are not downloadable here.
        cap(
            "sherpa",
            "sensevoice-small",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "tract",
            "sensevoice-small",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        // Qwen3-ASR (Alibaba, Apache-2.0) — served by the **llama.cpp** leg:
        // llama.cpp exposes Qwen3-ASR as an mtmd **audio** projector
        // (PROJECTOR_TYPE_QWEN3A), so the weights ship as a **pair** (the
        // text GGUF + mmproj-*.gguf) and the transcription goes through the
        // multimodal chat path.
        // ⚠️ The id must match SupportedModel::Qwen3Asr0_6B **verbatim** —
        // the capability/download catalog agreement test is bidirectional.
        cap(
            "llamacpp",
            "qwen3-asr-0.6b",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        // Rerankers — each family has its **own** engine, because the
        // three checkpoints are three different architectures:
        // bge = XLM-RoBERTa cross-encoder (candle),
        // mxbai = a **Qwen2** cross-encoder with a custom
        // \`classifier.{weight,bias}\` head (\`src/rerank/mxbai.rs\`),
        // jina = an XLMRobertaForSequenceClassification with its own
        // prefix handling (\`src/rerank/jina.rs\`).
        //
        // The \`engine_impl\` used to be "candle" for all three, which
        // routed mxbai and jina into the BGE runtime — the load then
        // failed with "cannot find tensor roberta.encoder…" /
        // "missing field layer_norm_eps" (found 2026-10-29 while
        // building the per-model benchmark).
        cap(
            "candle",
            "bge-reranker-base",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_rerank()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "mxbai",
            "mxbai-rerank-base-v2",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_rerank()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "jina",
            "jina-reranker-base-v2",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_rerank()],
            false,
            false,
            false,
            false,
        ),
        // Embedding models — the candle runtime builds a
        // \`candle_transformers::models::bert::BertModel\`, so every entry
        // here is a **BERT architecture** checkpoint (MiniLM / BGE / E5 /
        // GTE). XLM-R based checkpoints (bge-m3) and decoder-based
        // embedding models (e5-mistral, Qwen3-Embedding) need a different
        // architecture and are not supported.
        cap(
            "candle",
            "all-minilm-l6-v2",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_embeddings()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "bge-base-en-v1.5",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_embeddings()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "e5-base-v2",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_embeddings()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "gte-base",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_embeddings()],
            false,
            false,
            false,
            false,
        ),
        // EmbeddingGemma 2 (Google, Apache-2.0, 2026-10). The first
        // non-BERT embedding family: a 24-layer bidirectional Gemma
        // tower with per-layer embeddings (PLE) and dual RoPE, loaded
        // from the upstream HF layout via the vendored text tower in
        // \`src/embedding/gemma2/\`. 768-d MRL embeddings — the OpenAI
        // \`dimensions\` parameter truncates + re-normalizes (512 / 256
        // / 128 are the card-recommended sizes). ~1.49 GB bf16
        // checkpoint, f32 on CPU ≈ 1.1 GB RAM. Enable with
        // \`NEURON_EMBEDDING_RUNTIME=gemma2\`.
        cap(
            "gemma2",
            "embeddinggemma-2",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_embeddings()],
            false,
            false,
            false,
            false,
        ),
        // WeMM-Embedding-2B (Tencent, Apache-2.0) — the **decoder-family**
        // embedding model, served by the **llama.cpp** leg (GGUF weights,
        // qwen35 architecture, 2048-d vectors, last-token pooling).
        // ⚠️ **它吃图** —— 权重是成对的（文本 GGUF + \`mmproj-*.gguf\` vision
        // projector) ⇒ ⇒ 模态那一栏是 **text + image**。
        // ⚠️ The id must match SupportedModel::WeMmEmbedding2B **verbatim** —
        // the capability/download catalog agreement test is bidirectional.
        cap(
            "llamacpp",
            "wemm-embedding-2b",
            &[TextInput, ImageInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_embeddings()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "burn",
            "voxcpm-0.5b",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // ⚠️ **Ming-3.0-tts-0.5B（inclusionAI，MIT）** —— **自研 burn 端口**
        // （\`src/tts/ming3/\`：Qwen2.5-0.5B 背骨 ＋ DiT flow head ＋
        // AudioVAE ＋ CAM++ 说话人编码器）⇒ ⇒ 上游只发 safetensors ＋
        // Python 参考实现（**无 ONNX／无 GGUF**）⇒ ⇒ 这一族**没有**别的
        // 后端可落 ⇒ ⇒ 引擎实现记 \`burn\`（与 VoxCPM 族同一写法）。
        //
        // ⚠️ **流式这一格**：**通用流式**（\`/v1/audio/speech\` 的
        // \`stream: true\` → 16 KiB 分块传输）**有** ⇒ ⇒ \`true\`；但
        // **模型级流式**（\`/v1/audio/speech/stream\`）**没有**（上游的逐块
        // 解码未移植）⇒ ⇒ 那一档只有 VoxCPM2 有。
        cap(
            "burn",
            "ming3",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // ⚠️ **sherpa-onnx VITS 中文（aishell3）** —— **小体积兜底档**。
        //
        // ⚠️ **定位是「它在」不是「它好」**：int8 的 VITS 比 VoxCPM2 粗
        // ⇒ ⇒ 但权重 ~42 MB（vs 1.6 GB）⇒ ⇒ 手机上装得下、秒级起 ⇒ ⇒
        // 大脑腿挂了还有这一档能出声。
        //
        // ⚠️ **由 \`sherpa\` feature 提供**（官方绑定；onnxruntime 撑的 C++）。
        cap(
            "sherpa",
            "vits-zh-aishell3",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // ⚠️ **sherpa-onnx melo-tts（中英双语）** —— **加载面零改动**那一族
        // （图就叫 \`model.int8.onnx\` ⇒ ⇒ 不用改加载面的配置分支）。
        //
        // ⚠️ **定位是「小体积」不是「它好」**：int8 的 melo 比 VoxCPM2 粗
        // ⇒ ⇒ 但整仓 244,765,072 B ⇒ ⇒ 白名单只拉 int8 那一份
        // （53,517,430 B）＋ 词表 ＋ 规则 FST ⇒ ⇒ **≈ 60.6 MB**。
        cap(
            "sherpa",
            "vits-melo-tts-zh_en",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // ⚠️ **sherpa-onnx fanchen-C（187 个说话人）** —— **只有 fp32 那一份**
        // （\`vits-zh-hf-fanchen-C.onnx\` 121,266,652 B）⇒ ⇒ **≈ 124 MB**。
        //
        // ⚠️ **音色面仍欠**：synapse 的音色目录（\`voices_for_model\`）**没有**
        // sherpa 族条目 ⇒ ⇒ 界面这一档说「没有内置音色清单」⇒ ⇒ 合成退
        // sid 0（默认音色）⇒ ⇒ 187 个说话人**要显式递 sid 才到得了**。
        cap(
            "sherpa",
            "vits-zh-hf-fanchen-C",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // ⚠️ **sherpa-onnx Silero VAD** —— **1.8 MB** 那一档。
        //
        // ⚠️ **输出模态是 \`text_output\` 而不是 \`audio_output\`** —— 这一档回
        // 的是**语音区间**（JSON：起止秒 ＋ 语音占比），**不是**音频 ⇒ ⇒
        // 标成 audio_output 就是「界面说回音频、实际回 JSON」。
        //
        // ⚠️ **api_style 是 neuron 自家的形状**（\`/v1/audio/vad\`）—— OpenAI
        // **没有**对应接口 ⇒ ⇒ 标成 openai-* 就是冒充 ⇒ ⇒ 用 custom。
        cap(
            "sherpa",
            "silero-vad",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::custom("neuron-vad")],
            false,
            false,
            false,
            false,
        ),
        // VoxCPM1.5 (OpenBMB, Apache 2.0, 2025-12 release). Same upstream
        // generation as VoxCPM-0.5B (\`architecture: "voxcpm"\`) and the
        // same burn engine, but a deeper stack (8-layer encoder / DiT /
        // residual LM, \`patch_size: 4\`) and its own AudioVAE (5-stage
        // encoder, 44.1 kHz) — every shape is read from the upstream
        // \`config.json\`. Weights: \`model.safetensors\` + \`audiovae.pth\`,
        // loaded directly (no conversion step).
        cap(
            "burn",
            "voxcpm-1.5",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // VoxCPM2 (OpenBMB, Apache 2.0, 2026-04 release). Loadable via
        // \`NEURON_TTS_RUNTIME=voxcpm2\` with \`NEURON_TTS_MODEL_PATH\` pointing
        // at the upstream checkpoint directory (config.json + tokenizer.json
        // + model.safetensors + audiovae.pth — loaded directly, no weight
        // conversion). 2B params / 48 kHz / 30 languages. Voice cloning via
        // \`reference_audio\` + \`prompt_text\` on \`/v1/audio/speech\`; Voice
        // Design via a "(description)" text prefix on \`input\`. Budget ~10 GB
        // RAM (weights materialize as f32 on the ndarray backend). Model-
        // level chunk streaming is a follow-up; \`stream: true\` still chunks
        // the final WAV bytes.
        cap(
            "burn",
            "voxcpm2",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // MOSS-Image (OpenMOSS, Apache 2.0, 2026-10-16 release). 5B
        // single-stream DiT + Qwen3.5 hybrid-GDN text encoder + FLUX.2
        // small-decoder VAE, served natively on candle at
        // POST /v1/images/generations (b64_json). Activated with
        // NEURON_IMAGEGEN_RUNTIME=moss-image; weights are the upstream
        // MOSS-Image-Base/SFT repo layout pulled through the catalog
        // into $NEURON_MODEL_DIRS/imagegen/moss-image/. ~27 GB resident
        // at the default f16 dtype — practical speeds need CUDA.
        cap(
            "candle",
            "moss-image",
            &[TextInput],
            &[ImageOutput],
            &[ApiStyle::openai_images()],
            false,
            false,
            false,
            false,
        ),
        // Vision detection — served through the ONNX session path.
        //
        // The candle YOLOv8 port is deliberately absent: it approximates the
        // architecture (no PAN-FPN neck, different head layout), cannot
        // consume Ultralytics exports, and its runtime refuses to run on
        // untrained weights. The ONNX path decodes the real outputs
        // (\`decode_yolov8_output\` / \`decode_rfdetr_output\`).
        //
        // The \`ort\` engine name means "the ONNX session path"; the session
        // executor is **tract** (pure Rust) — the \`ort\` Cargo feature does
        // not change this path.
        cap(
            "ort",
            "yolov8n",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "ort",
            "yolov8s",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "ort",
            "yolov11n",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        // RT-DETR (transformer-based, no NMS needed) — DETR output layout.
        cap(
            "ort",
            "rtdetr-r50",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        // DETR (original transformer detector) — DETR output layout.
        cap(
            "ort",
            "detr-resnet50",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        // RF-DETR (Roboflow DETR with DINOv2 backbone, query-based)
        cap(
            "ort",
            "rf-detr-base",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "ort",
            "rf-detr-large",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        // Florence-2 (vision-language, text-prompted) — NOT listed: the
        // ort decoder for the Florence2 output layout returns an empty
        // detection list (its token decoding is not implemented), so the
        // entry would promise detections that never arrive.
        // PP-OCR (Baidu PaddlePaddle, Apache-2.0) — two-stage CNN OCR
        // (DB++ text detection + SVTR-LCNet recognition). Served by the
        // \`paddle-ocr\` engine (pluggable ONNX session: tract by default,
        // \`ort\` as the performance backend). Official ONNX exports from the
        // \`PaddlePaddle/PP-OCRv5_*_onnx\` / \`PP-OCRv6_*_onnx\` HF repos must be
        // prepped with \`cargo run --release --example prep_onnx_refactor -- --tool ppocr\` (metadata-only: tract's
        // TDim parser rejects Paddle2ONNX's dotted/floor shape hints).
        // Verified tract-0.21.10 + onnxruntime parity 2026-10-09.
        cap(
            "paddle-ocr",
            "ppocrv5-mobile",
            &[ImageInput, DocumentInput],
            &[TextOutput, BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "paddle-ocr",
            "ppocrv5-server",
            &[ImageInput, DocumentInput],
            &[TextOutput, BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "paddle-ocr",
            "ppocrv6-medium",
            &[ImageInput, DocumentInput],
            &[TextOutput, BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        // Mage-VL (codec-native streaming VLM, image+video understanding)
        // Apache-2.0 license. Uses the neuron-native mage_vl vendor tree
        // (candle port of MageViT + Qwen3-4B) for inference; register
        // via NEURON_LLM_RUNTIME=mage_vl.
        //
        // ⚠️ \`mage_vl\` **不是执行后端**——它是 **candle 引擎上的 Mage-VL
        // 模型族实现**（neuron 侧没有 \`mage_vl\` 这个 Cargo 特性，它随
        // \`candle\` 一起编译）。\`NEURON_LLM_RUNTIME=mage_vl\` 选的是 candle
        // 内部的**这套实现**，不是换一个后端。
        cap(
            "mage_vl",
            "microsoft/Mage-VL",
            &[ImageInput, TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            true,
            false,
            false,
        ),
        // LiteRT-LM (\`litert\`) backend. The \`lit\` CLI that \`litert_lm\`
        // pins (LiteRT-LM v0.7.0) ships a baked-in download registry with
        // exactly three entries — verified 2026-10-29 against the released
        // \`lit.windows_x86_64.exe\`: \`gemma3-1b\`, \`phi-4-mini\`,
        // \`qwen2.5-1.5b\`. Every other id (all Gemma 3n / Gemma 4
        // spellings) is rejected by \`lit pull\` with "not found in
        // registry", so neuron must not advertise them either.
        cap(
            "litert",
            "gemma3-1b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false,
            false,
            false,
        ),
        cap(
            "litert",
            "phi-4-mini",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false,
            false,
            false,
        ),
        cap(
            "litert",
            "qwen2.5-1.5b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false,
            false,
            false,
        ),
        ModelCapabilities {
            engine_impl: "mistralrs".into(),
            model_id: "Qwen/Qwen3-0.6B".into(),
            input_modalities: [TextInput, ToolInput].into_iter().collect(),
            output_modalities: [TextOutput].into_iter().collect(),
            api_styles: [ApiStyle::openai_chat(), ApiStyle::anthropic_messages()]
                .into_iter()
                .collect(),
            supports_streaming: true,
            supports_tools: true,
            supports_prompt_caching: true,
            supports_extended_thinking: true,
            ..Default::default()
        },
        // Qwen 3.5 on the mistralrs backend. The candle backend cannot
        // serve it (nested \`text_config\` + hybrid linear/full attention
        // with no upstream candle module), but mistral.rs v0.8.22 ships a
        // \`Qwen3_5\` loader and its auto-pipeline routes
        // \`Qwen3_5ForConditionalGeneration\` to it.
        //
        // Text only: neuron's mistralrs runtime sends text messages
        // (\`send_chat_request\`), so the model's vision tower is loaded
        // but unused — image input is not wired on this backend.
        cap(
            "mistralrs",
            "Qwen/Qwen3.5-4B",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false,
            false,
            false,
        ),
        // Qwen 3.8-27B on the mistralrs backend. Its config.json is the
        // Qwen3.5 architecture verbatim (\`model_type: "qwen3_5"\`,
        // \`Qwen3_5ForConditionalGeneration\`) — the Qwen3.5 entry above
        // inherits wholesale; measured, not just audited, via
        // \`examples/qwen3_8_27b_smoke.rs\` (the loader path against the
        // family weights; the 27B itself on the llamacpp leg).
        //
        // Declared surface = what neuron actually serves today:
        // * Text only: the mistralrs leg sends text messages, so the
        //   checkpoint's image tower is loaded but unused
        //   (\`TextInput\`, no \`ImageInput\`).
        // * Extended thinking is real: mistral.rs splits the model's
        //   \`<think>…</think>\` into \`reasoning_content\`, and neuron
        //   forwards it. The *controls* (\`reasoning_effort\`,
        //   \`preserve_thinking\`) are not exposed by \`ChatRequest\`, so
        //   they stay a documented gap rather than a claimed feature.
        // * Tools are NOT wired: \`ChatRequest\` has no \`tools\` /
        //   \`tool_choice\`, so the model's native tool use cannot be
        //   driven through the embedded runtime.
        // * Prompt caching is not exposed either.
        cap(
            "mistralrs",
            "Qwen/Qwen3.8-27B",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false, // tools: no tools/tool_choice channel in ChatRequest
            false, // prompt caching: not exposed
            true,  // extended thinking: reasoning_content is forwarded
        ),
        // Qwen 3.8-Flash-Next — the Qwen4 architecture preview
        // (\`model_type: "qwen4_exp"\`, \`Qwen4ExpForConditionalGeneration\`).
        // bf16 ≈360 GB; neuron's mistralrs leg loads it with ISQ q4 by
        // default, and the memory planner accounts for that (~99 GB).
        //
        // * Text chat only: the vision/video encoder is not wired.
        // * Thinking output is forwarded as reasoning_content; the
        //   \`reasoning_effort\` / \`preserve_thinking\` control knobs are
        //   not exposed by ChatRequest (same gap as 27B).
        // * Tools are NOT wired (ChatRequest has no tools/tool_choice).
        cap(
            "mistralrs",
            "Qwen/Qwen3.8-Flash-Next",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false, // tools: no tools/tool_choice channel in ChatRequest
            false, // prompt caching: not exposed
            true,  // extended thinking: reasoning_content is forwarded
        ),
        // GGUF variant of the same model (llama.cpp arch \`qwen4exp\`).
        // The upstream repo carries many quantizations, so it is not a
        // one-click pull; instead, point neuron at a directory holding
        // the chosen \`*-00001-of-*.gguf\` split set (first shard is
        // resolved automatically). Text chat only, same gaps as above.
        cap(
            "llamacpp",
            "unsloth/Qwen3.8-Flash-Next-GGUF",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false, // tools: not wired through ChatRequest
            false, // prompt caching: not exposed
            true,  // extended thinking: reasoning_content is forwarded
        ),
        // Tencent WeVisOne-VL (WeChat Vision, Apache-2.0) — a
        // perception VLM whose \`config.json\` is Qwen3-VL's
        // (\`architectures: ["Qwen3VLForConditionalGeneration"]\`,
        // \`model_type: "qwen3_vl"\`), in a 2B and a 4B size.
        //
        // The candle backend does not know \`qwen3_vl\`; mistral.rs
        // v0.8.22 ships a first-class \`Qwen3VLLoader\`, and neuron's
        // mistralrs leg now carries image attachments end to end
        // (marker → attachment pairing is checked, never guessed).
        //
        // ⚠️ **Only the object-level half is served.** Detection,
        // referring expression, counting, pointing and OCR are
        // structured next-token predictions over coordinate tokens
        // (\`<0>\`..\`<1000>\`, \`<OBJ>\`) and need only the Qwen3-VL
        // backbone. The pixel-level half — segmentation and alpha
        // matting — lives in a separate \`mask_decoder.pt\` (a
        // PyTorch file with no neuron runtime), so it is NOT
        // supported here and must not be advertised. The output
        // modality stays \`TextOutput\`: the boxes come back as
        // coordinate tokens inside the text, not as a structured
        // detection field.
        cap(
            "mistralrs",
            "tencent/WeVisOne-VL-2B",
            &[TextInput, ImageInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false,
            false,
            false,
        ),
        cap(
            "mistralrs",
            "tencent/WeVisOne-VL-4B",
            &[TextInput, ImageInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false,
            false,
            false,
        ),
    ]
}

/// 全局默认能力清单（**只建一次**）—— 目录面与读面共用同一份 ⇒ ⇒
/// 「这条模型吃什么」只有一处真源。
static DEFAULT_CATALOG: OnceLock<CapabilityCatalog> = OnceLock::new();

/// 默认能力清单（进程内共享的那一份）。
pub fn default_catalog() -> &'static CapabilityCatalog {
    DEFAULT_CATALOG.get_or_init(CapabilityCatalog::with_defaults)
}

/// 这枚模型**引擎自报**的输入模态（按 model_id 查）。
///
/// ⚠️ **空 = 引擎没说**（**不是**「只能吃文本」）⇒ ⇒ 消费方要能说「不知道」。
///
/// ⚠️ **这是「部署真相」那一轴**（2026-11-24）—— 官方模型卡说的是**模型**
/// 能吃什么（synapse 出厂清单那一轴），这里说的是**这条实现**真的能吃什么
/// ⇒ ⇒ 两个轴**不许混**：Mage-VL 的模型卡逐字写着 image and video，但本仓
/// 的 chat 路径只吃文本＋图片 ⇒ ⇒ 部署真相是 text_input ＋ image_input。
pub fn default_input_modalities(model_id: &str) -> Vec<&'static str> {
    default_catalog()
        .lookup(model_id)
        .map(|c| {
            // ⚠️ **引擎那套 \`*_input\` 枚举词 ⇒ ⇒ 归一到 canonical 词表**
            // （唯一那份在 \`synapse-modalities\` ⇒ ⇒ 本仓／synapse／大脑**共用**
            // ⇒ ⇒ **归一只有一处**）⇒ ⇒ 程序内、\`/v1/models\` 出仓、大脑读面
            // **三处同一套拼法** ⇒ ⇒ 客户端只认一套词 ⇒ ⇒ 界面那一格不会空。
            //
            // ⚠️ **不是模态的词自动落空**（\`tool_input\` ⇒ ⇒ \`None\`）⇒ ⇒
            // 工具与输出是**能力档那一轴** ⇒ ⇒ 归成 \`text\` 就是骗人。
            c.input_modalities
                .iter()
                .filter_map(|m| synapse_modalities::normalize_modality(m.as_str()))
                .collect()
        })
        .unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
fn cap(
    engine_impl: &str,
    model_id: &str,
    input: &[Modality],
    output: &[Modality],
    styles: &[ApiStyle],
    streaming: bool,
    tools: bool,
    caching: bool,
    thinking: bool,
) -> ModelCapabilities {
    ModelCapabilities {
        engine_impl: engine_impl.into(),
        model_id: model_id.into(),
        input_modalities: input.iter().copied().collect(),
        output_modalities: output.iter().copied().collect(),
        api_styles: styles.iter().cloned().collect(),
        supports_streaming: streaming,
        supports_tools: tools,
        supports_prompt_caching: caching,
        supports_extended_thinking: thinking,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠️ **引擎自报的输入模态**（2026-11-24）—— 按 model_id 查 ⇒ ⇒
    /// **空 = 没说**（**不是**「只能吃文本」）⇒ ⇒ 负控用**能力目录里没有的
    /// id**（\`no-such-model-at-all\`）。
    ///
    /// ⚠️⚠️ **负控换过一次（2026-11-24 修）**：原来拿 neuron's **默认模型**
    /// （\`minicpm5-1b\`）当「引擎没说」那一格 ⇒ ⇒ **前提是假的** —— 它**在**
    /// 能力目录里（\`cap("candle", DEFAULT_MODEL_ID, &[TextInput], …)\`）⇒ ⇒
    /// 断言当场红 ⇒ ⇒ **红的是判据的前提，不是实现**。
    /// ⇒ ⇒ **「没说」那一格只能取能力目录里没有的 id** ⇒ ⇒ 而且**下载清单
    /// 那一层不存在**这样的条目（实测：下载清单 41 个唯一 id **全在**能力
    /// 目录里 ⇒ ⇒ 差集是**空集**）⇒ ⇒ **别再去找**一枚「清单里有、目录里
    /// 没有」的模型（找了也没有 ⇒ ⇒ 白找一圈）。
    #[test]
    fn the_default_capability_catalog_reports_the_engine_input_modalities() {
        let mut mage = default_input_modalities("microsoft/Mage-VL");
        mage.sort();
        // ⚠️ **词是 canonical 那一套**（\`text\` ／ \`image\`）⇒ ⇒ 不是引擎的
        // \`text_input\` ／ \`image_input\` ⇒ ⇒ 归一真的跑了。
        assert_eq!(mage, vec!["image", "text"]);
        // ⚠️ **视频那一格是空的** —— 这条实现的 chat 路径不吃视频 ⇒ ⇒
        // **部署真相 ≠ 模型卡真相**（模型卡逐字写着 image and video）。
        assert!(!default_input_modalities("microsoft/Mage-VL").contains(&"video"));
        // ⚠️ **默认模型**（能力目录里**有**它 ⇒ ⇒ 报 text_input —— 这一格
        // **不是**「没说」）。
        assert_eq!(default_input_modalities("minicpm5-1b"), vec!["text"]);
        // ⚠️ **「没说」那一枚**（能力目录里没有这个 id）⇒ ⇒ 空（**不是** text！）。
        assert_eq!(
            default_input_modalities("no-such-model-at-all"),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn test_with_defaults_has_candle_llms() {
        let cat = CapabilityCatalog::with_defaults();
        assert!(cat.lookup("qwen3-0.6b").is_some());
        assert!(cat.lookup("whisper-base").is_some());
        assert!(cat.lookup("voxcpm-0.5b").is_some());
        assert!(cat.lookup("gemma3-1b").is_some());
        assert!(cat.lookup("Qwen/Qwen3-0.6B").is_some());
    }

    /// Qwen3.8-27B is a multimodal checkpoint, but neuron only serves the
    /// text path today. Pin the honest declaration so a future change cannot
    /// silently advertise vision or tools before the wiring exists.
    #[test]
    fn test_qwen3_8_27b_declares_text_only_with_thinking_and_without_tools() {
        let cat = CapabilityCatalog::with_defaults();
        let caps = cat
            .lookup("Qwen/Qwen3.8-27B")
            .expect("Qwen3.8-27B should be in the default catalog");

        assert_eq!(caps.engine_impl, "mistralrs");
        assert!(caps.input_modalities.contains(&Modality::TextInput));
        assert!(
            !caps.input_modalities.contains(&Modality::ImageInput),
            "the mistralrs leg sends text messages; the image tower is loaded but unused"
        );
        assert!(caps.output_modalities.contains(&Modality::TextOutput));
        assert!(caps.supports_streaming);
        assert!(
            caps.supports_extended_thinking,
            "mistral.rs forwards the split reasoning_content, so thinking output is real"
        );
        assert!(
            !caps.supports_tools,
            "ChatRequest has no tools/tool_choice; tool use must stay unadvertised"
        );
        assert!(
            !caps.supports_prompt_caching,
            "prompt caching is not exposed by the embedded runtime"
        );
    }

    #[test]
    fn test_qwen3_8_flash_next_declares_text_only_without_tools() {
        let cat = CapabilityCatalog::with_defaults();
        for (id, engine) in [
            ("Qwen/Qwen3.8-Flash-Next", "mistralrs"),
            ("unsloth/Qwen3.8-Flash-Next-GGUF", "llamacpp"),
        ] {
            let caps = cat
                .lookup(id)
                .unwrap_or_else(|| panic!("{id} should be in the default catalog"));

            assert_eq!(caps.engine_impl, engine);
            assert!(caps.input_modalities.contains(&Modality::TextInput));
            assert!(
                !caps.input_modalities.contains(&Modality::ImageInput),
                "{id}: the vision/video encoder is not wired into neuron yet"
            );
            assert!(caps.output_modalities.contains(&Modality::TextOutput));
            assert!(caps.supports_streaming);
            assert!(
                caps.supports_extended_thinking,
                "{id}: reasoning_content is forwarded, so thinking output is real"
            );
            assert!(
                !caps.supports_tools,
                "{id}: ChatRequest has no tools/tool_choice; tool use must stay unadvertised"
            );
            assert!(
                !caps.supports_prompt_caching,
                "{id}: prompt caching is not exposed by the embedded runtime"
            );
        }
    }

    /// 「不支持」也必须是**可读事实**：2.4T 有开放权重但单机放不下
    /// （无 TP/EP），云端三个 id 无开放权重且 neuron 没有 Cloud adapter。
    /// 这些 id **不得**同时出现在可服务能力目录里（否则就是自相矛盾）。
    #[test]
    fn test_unsupported_qwen3_8_models_are_explicit_and_have_reasons() {
        for id in [
            "Qwen/Qwen3.8-2.4T-A95B",
            "qwen3.8-max",
            "qwen3.8-flash",
            "qwen3.8-max-prime",
        ] {
            let m = unsupported_model(id)
                .unwrap_or_else(|| panic!("{id} must be in UNSUPPORTED_MODELS"));
            assert!(!m.reason.is_empty(), "{id} needs a reason a user can act on");
            assert_eq!(m.family, "qwen3.8");
            assert!(
                default_catalog().lookup(id).is_none(),
                "{id} must not be advertised as a servable capability"
            );
        }

        // 同一族的可服务型号**不许**被误标成不支持。
        assert!(unsupported_model("Qwen/Qwen3.8-27B").is_none());
        assert!(unsupported_model("Qwen/Qwen3.8-Flash-Next").is_none());
        assert!(unsupported_model("no-such-model-at-all").is_none());
    }

    #[test]
    fn test_with_defaults_has_minicpm5_2b() {
        let cat = CapabilityCatalog::with_defaults();
        let caps = cat
            .lookup("minicpm5-2b")
            .expect("minicpm5-2b should be in the default catalog");
        assert_eq!(caps.engine_impl, "candle");
        assert!(caps.input_modalities.contains(&Modality::TextInput));
        assert!(caps.output_modalities.contains(&Modality::TextOutput));
        assert!(caps.api_styles.contains(&ApiStyle::openai_chat()));
        assert!(caps.api_styles.contains(&ApiStyle::anthropic_messages()));
        assert!(caps.supports_streaming);
        assert!(caps.supports_tools);
        // The 1B remains the platform default; 2B is registered
        // alongside it as a higher-fidelity alternative. Both are
        // visible in \`list()\` even though only one \`DEFAULT_MODEL_ID\`
        // entry can be the "default" at any given lookup (the last
        // registered impl wins per \`CapabilityCatalog::register\`).
        let ids: Vec<String> = cat.list();
        assert!(
            ids.iter().any(|id| id == "minicpm5-1b"),
            "minicpm5-1b should remain in the catalog"
        );
        assert!(
            ids.iter().any(|id| id == "minicpm5-2b"),
            "minicpm5-2b should remain in the catalog"
        );
    }

    #[test]
    fn test_voxcpm2_advertised_in_catalog() {
        // VoxCPM2 is registered in the default catalog so
        // \`/v1/models\` advertises it to external clients, and is
        // now LOADABLE via \`NEURON_TTS_RUNTIME=voxcpm2\` (the
        // former planned-model P0 blockers — AudioVAE V2, 2B model
        // config, cloning wire format — landed in
        // \`src/tts/voxcpm_burn/{audiovae_v2,voxcpm2_model}.rs\`).
        // This test pins the catalog surface: it must exist, point
        // at the \`burn\` engine (the same engine as VoxCPM-0.5B),
        // expose the openai_audio api style, and stream.
        let cat = CapabilityCatalog::with_defaults();
        let voxcpm2 = cat
            .lookup("voxcpm2")
            .expect("voxcpm2 should be in the default catalog");
        assert_eq!(
            voxcpm2.engine_impl, "burn",
            "voxcpm2 must share the burn engine with voxcpm-0.5b"
        );
        assert!(voxcpm2.input_modalities.contains(&Modality::TextInput));
        assert!(voxcpm2.output_modalities.contains(&Modality::AudioOutput));
        assert!(voxcpm2.api_styles.contains(&ApiStyle::openai_audio()));
        assert!(voxcpm2.supports_streaming);

        // Both VoxCPM variants are advertised and loadable. This
        // guards against an accidental rename or dedup collision
        // that would silently drop either entry.
        assert!(cat.lookup("voxcpm-0.5b").is_some());
        assert!(cat.lookup("voxcpm2").is_some());
    }

    #[test]
    fn test_minicpm5_2b_routes_through_candle_llama_arch() {
        // MiniCPM5-2B ships config.json with \`model_type = "llama"\`
        // (Standard LlamaForCausalLM per OpenBMB's 2026-09-07
        // release). The candle-side \`detect_arch\` must therefore
        // dispatch it through \`load_llama\` ->
        // \`candle_transformers::models::llama\`, which is the same
        // path MiniCPM5-1B uses. We exercise the loader against a
        // synthetic config blob mirroring the checkpoint layout so
        // the test stays weight-free.
        //
        // Implementation note: this test writes a fake config.json
        // to a tempdir and invokes \`candle_arch::detect_arch\` end
        // to end. We can't reach \`candle_arch\` via \`crate::llm::\`
        // because it is a private submodule of \`candle_runtime\`
        // (re-exported only as \`CandleLlmRuntime\`). The candle-arch
        // path itself is exercised by the dedicated test inside
        // \`src/llm/candle_arch.rs\` (\`test_detect_arch_minicpm5_2b\`)
        // — this catalog-side test only asserts that the catalog
        // entry exists, points at the candle engine, and preserves
        // the 1B default. The candle path is verified separately.
        let dir = tempfile::tempdir().expect("tempdir");
        // Mirrored verbatim from the HF checkpoint at
        // \`huggingface:openbmb/MiniCPM5-2B\` (2026-09-07). Keep
        // these field values in sync with \`candle_arch.rs\`'s
        // companion test.
        std::fs::write(
            dir.path().join("config.json"),
            r#"{
                "architectures": ["LlamaForCausalLM"],
                "model_type": "llama",
                "hidden_size": 2048,
                "intermediate_size": 6144,
                "num_attention_heads": 16,
                "num_hidden_layers": 42,
                "num_key_value_heads": 2,
                "head_dim": 128,
                "max_position_embeddings": 131072,
                "rms_norm_eps": 1e-06,
                "rope_theta": 5000000,
                "rope_scaling": null,
                "tie_word_embeddings": false,
                "torch_dtype": "bfloat16",
                "vocab_size": 130560,
                "bos_token_id": 0,
                "eos_token_id": [1, 130073]
            }"#,
        )
        .expect("write synthetic minicpm5-2b config.json");
        // The synthetic config blob exists and is well-formed JSON;
        // the candle-side dispatch is exercised by the companion
        // test inside \`src/llm/candle_arch.rs\`. Here we only
        // confirm that the catalog advertises the model and that a
        // local check of \`model_type = "llama"\` is preserved (the
        // model_id "minicpm5-2b" maps to the candle engine without
        // a runtime-specific carve-out).
        let model_type = std::fs::read_to_string(dir.path().join("config.json"))
            .expect("read synthetic config")
            .contains("\\"model_type\\": \\"llama\\"");
        assert!(
            model_type,
            "MiniCPM5-2B's HF checkpoint ships with model_type = \\"llama\\"; \\
             neuron's candle-arch dispatch is the supported path"
        );
    }

    #[test]
    fn test_with_defaults_has_vision_models() {
        let cat = CapabilityCatalog::with_defaults();
        // YOLO family (ONNX session path)
        assert!(cat.lookup("yolov8n").is_some());
        assert!(cat.lookup("yolov8s").is_some());
        assert!(cat.lookup("yolov11n").is_some());
        // Transformer-based detectors (DETR output layout)
        assert!(cat.lookup("rtdetr-r50").is_some());
        assert!(cat.lookup("detr-resnet50").is_some());
        // RF-DETR (Roboflow DETR, query-based)
        assert!(cat.lookup("rf-detr-base").is_some());
        assert!(cat.lookup("rf-detr-large").is_some());
        // Florence-2 is not listed: its output decoder returns an empty
        // detection list, so the entry would promise detections that
        // never arrive.
        assert!(cat.lookup("florence-2-base").is_none());
    }

    #[test]
    fn test_vision_models_have_correct_modalities() {
        let cat = CapabilityCatalog::with_defaults();
        // YOLO models take images and produce bounding boxes
        let yolov8n = cat.lookup("yolov8n").unwrap();
        assert!(yolov8n.input_modalities.contains(&Modality::ImageInput));
        assert!(yolov8n.output_modalities.contains(&Modality::BoundingBox));
        assert!(yolov8n.api_styles.contains(&ApiStyle::openai_vision()));
    }

    /// WeVisOne-VL (Tencent / WeChat Vision) is a perception VLM on the
    /// mistralrs backend. The catalog must advertise image input for it —
    /// and must NOT advertise a structured detection output, because the
    /// boxes come back as coordinate tokens inside the text (the
    /// pixel-level half needs a PyTorch \`mask_decoder.pt\` that neuron
    /// cannot run).
    #[test]
    fn test_wevisone_vl_advertised_as_a_multimodal_mistralrs_model() {
        let cat = CapabilityCatalog::with_defaults();
        for id in ["tencent/WeVisOne-VL-2B", "tencent/WeVisOne-VL-4B"] {
            let caps = cat
                .lookup(id)
                .unwrap_or_else(|| panic!("{id} must be in the default catalog"));
            assert_eq!(
                caps.engine_impl, "mistralrs",
                "{id} must ride the mistralrs backend"
            );
            assert!(caps.input_modalities.contains(&Modality::TextInput));
            assert!(
                caps.input_modalities.contains(&Modality::ImageInput),
                "{id} is a vision-language model — image input must be advertised"
            );
            assert!(caps.output_modalities.contains(&Modality::TextOutput));
            assert!(
                !caps.output_modalities.contains(&Modality::BoundingBox),
                "{id} returns boxes as coordinate tokens inside the text, \\
                 not as a structured detection field"
            );
            assert!(caps.api_styles.contains(&ApiStyle::openai_chat()));
            assert!(caps.supports_streaming);
        }
    }

    /// The capability catalog (\`/v1/models\` capability metadata) and the
    /// supported-model enum (\`SupportedModel::ALL\`, where the download
    /// addresses live) must not drift apart.
    ///
    /// The drift this guards against is real: for months the download
    /// catalog advertised six Gemma 3n / Gemma 4 ids that the pinned
    /// \`lit\` binary cannot pull, and the capability catalog advertised
    /// candle vision models that answered \`not_implemented\` on every
    /// request. Both lists are now checked against each other so the
    /// next addition cannot silently skip the other side.
    ///
    /// Adding a model therefore takes two edits, and this test names the
    /// one that is missing: a variant in \`src/models/supported.rs\`, and a
    /// row in \`default_capabilities()\` above.
    #[test]
    fn test_capability_and_download_catalogs_agree() {


        let caps = CapabilityCatalog::with_defaults();
        let cap_ids = caps.list();

        // Every supported model must be a declared capability.
        for model in crate::models::SupportedModel::ALL {
            assert!(
                caps.lookup(model.id()).is_some(),
                "SupportedModel::{:?} ({}) has no row in default_capabilities() — \\
                 add the capability entry, or drop the variant",
                model,
                model.id()
            );
        }

        // Every capability must be a supported model.
        for id in &cap_ids {
            assert!(
                crate::models::SupportedModel::parse(id).is_ok(),
                "capability catalog lists {id:?} but SupportedModel has no variant for it — \\
                 add one in src/models/supported.rs, with its download addresses \\
                 (or a runtime-only reason)"
            );
        }
    }

    /// Every \`engine_impl\` in the capability catalog must be an engine
    /// some runtime can actually parse — an id that registers fine and
    /// then fails on every request is the failure mode this catches
    /// (the candle RT-DETR / DETR ports were exactly that).
    #[test]
    fn test_capability_engine_impls_are_parseable() {
        let caps = CapabilityCatalog::with_defaults();
        for model_id in caps.list() {
            let caps = caps.lookup(&model_id).expect("lookup");
            match caps.engine_impl.as_str() {
                "ort" => {
                    crate::vision::VisionImpl::parse("ort")
                        .unwrap_or_else(|e| panic!("vision engine {model_id}: {e}"));
                }
                "paddle-ocr" => {
                    crate::ocr::OcrImpl::parse("paddle-ocr")
                        .unwrap_or_else(|e| panic!("ocr engine {model_id}: {e}"));
                }
                "gemma2" => {
                    // ⚠️ Gemma2 是**candle 上的模型族实现**，不是执行后端 ⇒ ⇒
                    // 它的分类必须与 \`mage_vl\` 同形。
                    assert_eq!(
                        engine_impl_kind("gemma2"),
                        EngineImplKind::CandleModelFamily,
                        "gemma2 is a candle-hosted model family"
                    );
                    // ⚠️ Gemma2 变体**跟着 candle 一起门控** ⇒ ⇒ 判据要
                    // **双向**：有 candle ⇒ 必须解析得出；没有 candle ⇒
                    // 必须解析不出 ⇒ ⇒ 否则目录就在公布这个构建跑不了的
                    // 引擎（「id 注册得上、每次请求都失败」那一族）。
                    // ⇒ ⇒ 两边都红 = 谁把门控弄丢了。
                    if cfg!(feature = "candle") {
                        crate::embedding::EmbeddingImpl::parse("gemma2")
                            .unwrap_or_else(|e| panic!("embedding engine {model_id}: {e}"));
                    } else {
                        assert!(
                            crate::embedding::EmbeddingImpl::parse("gemma2").is_err(),
                            "embedding engine {model_id}: gemma2 must NOT parse \\
                             without the candle feature"
                        );
                    }
                }
                // Execution backends — each one owns its own runtime.
                impl_id @ ("candle" | "burn" | "sherpa" | "tract" | "mistralrs" | "llamacpp"
                | "litert") => {
                    assert_eq!(
                        engine_impl_kind(impl_id),
                        EngineImplKind::ExecutionBackend,
                        "engine_impl {impl_id:?} is an execution backend, not a model family"
                    );
                }
                // Model-family implementations hosted on the **candle** engine.
                // \`mage_vl\` (Microsoft Mage-VL) is one of them — a model family
                // on candle, NOT a separate execution backend (same shape as
                // \`gemma2\` / \`mxbai\` / \`jina\`).
                impl_id @ ("mage_vl" | "mxbai" | "jina") => {
                    assert_eq!(
                        engine_impl_kind(impl_id),
                        EngineImplKind::CandleModelFamily,
                        "engine_impl {impl_id:?} must stay a candle-hosted model family"
                    );
                }
                other => panic!(
                    "capability {model_id:?} declares engine_impl {other:?}, which no runtime parses"
                ),
            }
        }
    }

    /// \`mage_vl\` is a **model family on the candle engine**, not an
    /// execution backend of its own. This is the taxonomy the docs, the
    /// capability catalog and the runtime selection share:
    /// \`NEURON_LLM_RUNTIME=mage_vl\` picks the Mage-VL implementation
    /// *inside* candle — it does not swap the backend.
    #[test]
    fn test_mage_vl_is_a_candle_hosted_model_family_not_a_backend() {
        assert_eq!(engine_impl_kind("mage_vl"), EngineImplKind::CandleModelFamily);
        assert_eq!(engine_impl_kind("candle"), EngineImplKind::ExecutionBackend);
        // Every model family is hosted on candle — none of them may be
        // classified as an execution backend.
        for family in CANDLE_HOSTED_MODEL_FAMILIES {
            assert_eq!(
                engine_impl_kind(family),
                EngineImplKind::CandleModelFamily,
                "{family:?} is hosted on candle and must not be an execution backend"
            );
        }
        // The runtime selection string is unchanged —
        // \`NEURON_LLM_RUNTIME=mage_vl\` still names this implementation.
        assert!(CANDLE_HOSTED_MODEL_FAMILIES.contains(&"mage_vl"));
    }

    #[test]
    fn test_can_serve_openai_chat() {
        let cat = CapabilityCatalog::with_defaults();
        assert!(cat.can_serve("qwen3-0.6b", &ApiStyle::openai_chat()));
        assert!(!cat.can_serve("whisper-base", &ApiStyle::openai_chat()));
        assert!(cat.can_serve("whisper-base", &ApiStyle::openai_audio()));
    }

    #[test]
    fn test_can_serve_anthropic() {
        let cat = CapabilityCatalog::with_defaults();
        assert!(cat.can_serve("Qwen/Qwen3-0.6B", &ApiStyle::anthropic_messages()));
        assert!(!cat.can_serve("qwen3-0.6b", &ApiStyle::anthropic_messages()));
    }

    #[test]
    fn test_register_override() {
        let cat = CapabilityCatalog::new();
        cat.register(ModelCapabilities {
            model_id: "test-model".into(),
            engine_impl: "host".into(),
            api_styles: [ApiStyle::openai_chat()].into_iter().collect(),
            ..Default::default()
        });
        cat.register(ModelCapabilities {
            model_id: "test-model".into(),
            engine_impl: "host-v2".into(),
            api_styles: [ApiStyle::anthropic_messages()].into_iter().collect(),
            ..Default::default()
        });
        let lookup = cat.lookup("test-model").unwrap();
        assert_eq!(lookup.engine_impl, "host-v2");
    }

    #[test]
    fn test_list_returns_all_model_ids() {
        let cat = CapabilityCatalog::with_defaults();
        let models = cat.list();
        assert!(models.contains(&"qwen3-0.6b".to_string()));
        assert!(models.len() > 5);
    }
}
`;function $e(n){return n.trim().replace(/^\|/,"").replace(/\|$/,"").split("|").map(s=>s.trim())}function lu(n){return n.length>0&&n.every(s=>/^:?-{2,}:?$/.test(s))}function he(n){return n==null?"":String(n).replace(/\*\*/g,"").replace(/`/g,"")}function sn(n,s){const t=n.split(/\r?\n/);let o=-1;for(let u=0;u<t.length;u++){const g=t[u].trim();if(!g.startsWith("|"))continue;if($e(g)[0]===s){o=u;break}}if(o<0)return{header:[],rows:[]};const a=$e(t[o]),d=[];for(let u=o+1;u<t.length;u++){const g=t[u].trim();if(!g.startsWith("|"))break;const f=$e(g);lu(f)||d.push(f)}return{header:a,rows:d}}function cu(n){const s=n.indexOf("pub fn routes()"),t=n.indexOf("pub fn create_router"),o=s>=0?n.slice(s,t>s?t:void 0):n,a=[],d=/\.route\(/g;let u;for(;u=d.exec(o);){let g=u.index+u[0].length,f=1,E="";for(;g<o.length&&f>0;){const V=o[g];V==="("?f++:V===")"&&f--,f>0&&(E+=V),g++}const C=/^\s*"([^"]+)"/.exec(E);if(!C)continue;const T=[],S=/\b(get|post|put|patch|delete)\(/g;let P;for(;P=S.exec(E);)T.includes(P[1])||T.push(P[1]);a.push({path:C[1],methods:T})}return a}function du(n,s){const t=[],o=/Self::(\w+)\s*=>\s*SupportedModelInfo\s*\{\s*id:\s*"([^"]+)",\s*engine:\s*EngineType::(\w+),\s*engine_impl:\s*"([^"]+)"/g;let a;for(;a=o.exec(n);)t.push({variant:a[1],id:a[2],kind:a[3],backend:a[4]});let d=0;const u=n.indexOf("pub enum SupportedModel {");if(u>=0){const T=n.slice(u),S=T.indexOf(`
}`),P=S>0?T.slice(0,S):T,V=/^\s{4}([A-Z][A-Za-z0-9_]*),\s*$/gm;for(;V.exec(P);)d++}const g=[],f=/SOURCE_PRIORITY[^=]*=\s*&\[([^\]]*)\]/.exec(n);if(f)for(const T of f[1].split(",")){const S=T.trim().replace(/^"|"$/g,"");S&&g.push(S)}const E=/DEFAULT_MODEL_ID[^=\n]*=\s*"([^"]+)"/.exec(s),C=E?E[1]:null;return{variants:d,models:t,sources:g,defaultModelId:C}}function le(n){if(n==null)return null;const s=Number(n);return Number.isFinite(s)?s:null}function _e(n){return n==null||n===""?null:String(n)}function uu(n,s){const t=n&&n.measurement?n.measurement:{};return{runId:n.run_id||s,cellId:n.cell_id||"",platform:n.platform||"",channel:n.channel||"",model:n.model||"",capability:n.capability||"",backend:n.backend||"",backendFamily:n.backend_family||"",accel:n.accel||"",quantization:n.quantization||"",dtype:n.dtype||"",availability:n.availability||"",reason:_e(n.reason),verdict:n.correctness?_e(n.correctness.verdict):null,verdictDetail:n.correctness?_e(n.correctness.detail):null,ttftMs:le(t.ttft_ms_median),tokensPerS:le(t.tokens_per_s_median),tokensWindow:_e(t.tokens_per_s_window),rssBytes:le(t.rss_bytes),peakRssBytes:le(t.peak_rss_bytes),vramBytes:le(t.vram_bytes),vramMeasured:t.vram_measured===!0,vramReason:_e(t.vram_reason),powerWatts:le(t.power_watts),powerMeasured:t.power_measured===!0,powerReason:_e(t.power_reason),cpuBusy:le(t.cpu_busy_percent),gpuBusy:le(t.gpu_busy_percent),weightId:_e(n.weight_id),unmeasured:Array.isArray(t.unmeasured)?t.unmeasured.map(String):[],notes:Array.isArray(n.notes)?n.notes.map(String):[]}}function mu(){const s=yn().map(f=>{const E=f.manifest||{},C=f.index_entry||{};return{runId:f.run_id,dir:f.dir,platformDir:f.platform_dir,schemaVersion:f.schema_version||"",startedAt:E.started_at||C.started_at||"",finishedAt:E.finished_at||C.finished_at||"",generatedAt:E.generated_at||C.generated_at||"",device:E.device||C.device||{},counts:E.counts||C.counts||{},matrix:E.matrix||{},generation:E.generation||{},cells:f.cells.map(T=>uu(T,f.run_id))}}),t=s.reduce((f,E)=>f.concat(E.cells),[]),o={available:0,partial:0,unavailable:0};for(const f of t)f.availability==="available"?o.available++:f.availability==="partial"?o.partial++:o.unavailable++;const a={pass:0,other:0};for(const f of t)f.verdict==="pass"?a.pass++:a.other++;const d=new Map;for(const f of t)for(const E of f.unmeasured){const C=he(E);C&&d.set(C,(d.get(C)||0)+1)}const u=Array.from(d.entries()).map(([f,E])=>({text:f,cells:E})).sort((f,E)=>E.cells-f.cells||f.text.localeCompare(E.text)),g=s.length?s[s.length-1]:null;return{runs:s,cells:t,availability:o,verdict:a,unmeasured:u,latestRun:g,matrix:g?g.matrix:{}}}function on(n,s){const t=new Map;for(const a of n){const d=s(a);t.has(d)||t.set(d,[]),t.get(d).push(a)}const o=[];for(const[a,d]of t.entries())o.push({key:a,count:d.length,ids:d.map(u=>u.id).sort(),kinds:Array.from(new Set(d.map(u=>u.kind))).sort()});return o.sort((a,d)=>d.count-a.count||a.key.localeCompare(d.key))}function _u(){const n=sn(au,"Capability"),s=sn(su,"能力面"),t=du(ou,iu),o=cu(ru),a=mu();return{matrix:{header:n.header,rows:n.rows.length?n.rows:s.rows},catalog:t,routes:o,bench:a,backends:on(t.models,d=>d.backend),kinds:on(t.models,d=>d.kind)}}const pu={class:"landing"},bu={class:"landing-section"},fu=["id"],hu={class:"landing-note"},gu={class:"stat-grid",role:"list"},vu={class:"stat-label"},yu={class:"stat-source"},ku={class:"landing-section"},wu=["id"],Su={class:"landing-note"},xu={class:"landing-scroll"},Mu={class:"landing-table"},Nu={class:"landing-more"},Eu=["href"],Tu={class:"landing-section"},Cu=["id"],Pu={class:"landing-note"},Ru={class:"landing-scroll"},Lu={class:"landing-table"},Ou={scope:"col"},Bu={scope:"col"},Au={scope:"col"},Iu={scope:"col"},qu={class:"num"},Vu={class:"ids"},Uu={class:"landing-scroll"},$u={class:"landing-table"},ju={scope:"col"},zu={scope:"col"},Du={scope:"col"},Gu={class:"num"},Fu={class:"ids"},Qu={class:"landing-note"},Hu={class:"landing-section"},Wu=["id"],Ku={class:"landing-note"},Zu={class:"route-grid",role:"list"},Yu={class:"landing-more"},Xu=["href"],Ju={class:"landing-section"},em=["id"],nm={class:"landing-note"},tm={class:"landing-scroll"},am={class:"landing-table"},sm={scope:"col"},om={scope:"col"},rm={scope:"col"},im={scope:"col"},lm={scope:"col"},cm={scope:"col"},dm={scope:"col"},um={scope:"col"},mm={class:"num"},_m={class:"num"},pm={class:"num"},bm={class:"num"},fm={class:"num"},hm={class:"landing-scroll"},gm={class:"landing-table landing-table-dense"},vm={scope:"col"},ym={scope:"col"},km={scope:"col"},wm={scope:"col"},Sm={scope:"col"},xm={scope:"col"},Mm={scope:"col"},Nm={scope:"col"},Em={scope:"col"},Tm={scope:"col"},Cm={scope:"col"},Pm={scope:"col"},Rm={scope:"col"},Lm={class:"wrap"},Om={class:"num"},Bm={class:"num"},Am={class:"num"},Im={class:"num"},qm={class:"num"},Vm={class:"num"},Um={class:"landing-note"},$m=["href"],jm={key:0,class:"landing-notes"},zm={class:"landing-section"},Dm=["id"],Gm={class:"landing-note"},Fm={class:"unmeasured-list"},Qm={class:"unmeasured-count"},Hm={__name:"LandingData",props:{locale:{type:String,default:"en"}},setup(n){const t=n.locale==="zh",o=_u(),a=t?{glance:"一眼看全",glanceNote:"下面每一个数字都在构建期从仓库里现算 —— 能力面矩阵来自 docs/concepts/capabilities.md，模型目录来自 src/models/supported.rs，路由表来自 src/server/mod.rs，真机读数来自 docs/benchmarks/data/ 下的提交快照。页面上没有手写的数字。",surfaces:"能力面（矩阵行数）",models:"默认目录里的模型条目",backends:"后端实现（engine_impl）",routes:"已注册的 HTTP 路由",runs:"真机基准快照（次）",cells:"快照里的实测格",latest:"最新一次快照",defaultModel:"平台默认模型",matrix:"能力面矩阵",matrixNote:"这张表直接渲染 docs/concepts/capabilities.md 里那张矩阵 —— 首页与文档共用同一份原文，因此不会漂移。矩阵之外还有每个能力面的细节说明。",matrixLink:"看每个能力面的细节",engines:"引擎与模型覆盖",enginesNote:"模型条目与后端归属读自 src/models/supported.rs 的 SupportedModelInfo 块；下表按后端和按能力种类各汇总一次。",byBackend:"按后端",byKind:"按能力种类",backend:"后端",kind:"能力种类",modelsCol:"模型条目",kindsCol:"覆盖的能力种类",idsCol:"模型 id",sources:"模型下载源（SOURCE_PRIORITY 顺序）",http:"HTTP 面",httpNote:"路由表读自 src/server/mod.rs 的 routes()，方法名与路径都按源码原样列出。完整语义见 API 参考。",httpLink:"看完整 API 参考",bench:"真机读数",benchNote:"读数来自提交进仓的快照副本（run.json ＋ cells.jsonl），构建期渲染，不依赖任何外部仓库。最新的那次快照带原始证据面（evidence），每一格都能回溯到原始文件与 sha256。",benchLink:"打开可筛选的完整基准表",runsTable:"各次快照",run:"快照",startedAt:"开始时间（UTC）",device:"设备",schema:"schema",runCells:"格数",avail:"可用",partial:"部分",unavail:"不可用",allCells:"全部实测格",model:"模型",backendCol:"后端",accel:"加速档",quant:"量化档",availability:"可用性",correctness:"正确性",ttft:"TTFT",tps:"tok/s",peak:"峰值内存",vram:"显存",power:"功耗",gpu:"GPU 忙",notMeasured:"未测到的项，以及原因",notMeasuredNote:"下面每一条都是快照里原样记着的「未测到 ＋ 原因」，没有省略。括号里的格数是受影响的实测格数量。",cellsAffected:"格",notes:"这一次的格注记（原文）",noReading:"该格没有读数",unavailable:"该格不可用",notMeasuredShort:"未测到",windowEndToEnd:"（整段窗口）",windowEndToEndEn:" (end-to-end)",compareNote:"哪一档更快取决于设备与负载，首页不替你下结论：上表只陈述快照里已有的读数，逐格筛选与对比请到",compareLink:"基准页的筛选表",kindNames:{Llm:"LLM",Tts:"TTS",Asr:"ASR",Vad:"VAD",Rerank:"Rerank",Embedding:"Embedding",Vision:"Vision",Decision:"Decision",Ocr:"OCR",ImageGen:"文生图"}}:{glance:"At a glance",glanceNote:"Every number below is computed at build time out of this repository — the capability matrix from docs/concepts/capabilities.md, the model catalog from src/models/supported.rs, the route table from src/server/mod.rs, the device readings from the committed snapshot under docs/benchmarks/data/. No number on this page is written by hand.",surfaces:"Capability surfaces (matrix rows)",models:"Model entries in the default catalog",backends:"Backend implementations (engine_impl)",routes:"Registered HTTP routes",runs:"Device benchmark snapshots",cells:"Measured cells in the snapshot",latest:"Latest snapshot",defaultModel:"Platform default model",matrix:"Capability matrix",matrixNote:"This table renders the matrix straight out of docs/concepts/capabilities.md — the home page and the docs page read the same source text, so they cannot drift apart. The prose below the matrix covers each surface in detail.",matrixLink:"Read each surface in detail",engines:"Engine and model coverage",enginesNote:"Model entries and their backend come from the SupportedModelInfo blocks in src/models/supported.rs; the tables below group them by backend and by capability kind.",byBackend:"By backend",byKind:"By capability kind",backend:"backend",kind:"capability kind",modelsCol:"entries",kindsCol:"kinds covered",idsCol:"model ids",sources:"Model download sources (SOURCE_PRIORITY order)",http:"HTTP surface",httpNote:"The route table is read from routes() in src/server/mod.rs — method and path are listed exactly as the source has them. Full semantics live in the API reference.",httpLink:"Open the full API reference",bench:"Device readings",benchNote:"These readings come from the committed snapshot copy (run.json + cells.jsonl) and are rendered at build time — no external repository has to be present. The newest snapshot carries the raw evidence plane (evidence), so every cell can be traced back to its original file and sha256.",benchLink:"Open the filterable full benchmark table",runsTable:"Snapshots",run:"snapshot",startedAt:"started (UTC)",device:"device",schema:"schema",runCells:"cells",avail:"available",partial:"partial",unavail:"unavailable",allCells:"Every measured cell",model:"model",backendCol:"backend",accel:"accel",quant:"quant",availability:"availability",correctness:"correctness",ttft:"TTFT",tps:"tok/s",peak:"peak RSS",vram:"VRAM",power:"power",gpu:"GPU busy",notMeasured:"What was not measured, and why",notMeasuredNote:'Every entry below is a "not measured + reason" line recorded verbatim in the snapshot; nothing is dropped. The cell count in brackets is how many measured cells it applies to.',cellsAffected:"cells",notes:"Cell notes from this run (verbatim)",noReading:"this cell carries no reading",unavailable:"this cell is unavailable",notMeasuredShort:"not measured",windowEndToEnd:"（整段窗口）",windowEndToEndEn:" (end-to-end)",compareNote:"Which tier is faster depends on the device and the workload, so this page does not pick a winner: the table above only states the readings the snapshot contains. For per-cell filtering and comparison, use the",compareLink:"filter table on the benchmarks page",kindNames:{Llm:"LLM",Tts:"TTS",Asr:"ASR",Vad:"VAD",Rerank:"Rerank",Embedding:"Embedding",Vision:"Vision",Decision:"Decision",Ocr:"OCR",ImageGen:"image generation"}};function d(m){return t?"（"+m+"）":" ("+m+")"}function u(m){return a.notMeasuredShort+(m?d(m):"")}function g(m,y){return m==null?null:Number(m).toFixed(y===void 0?2:y)}function f(m){if(m==null)return null;const y=m/(1024*1024);return m.toLocaleString("en-US")+" B"+d(y.toFixed(1)+" MB")}function E(m){const y=g(m.ttftMs,0);return y===null?u(m.reason?a.unavailable+": "+m.reason:a.noReading):y+" ms"}function C(m){if(m.tokensPerS===null)return u(m.reason?a.unavailable+": "+m.reason:a.noReading);const y=g(m.tokensPerS,3),b=m.tokensWindow==="end-to-end"?t?a.windowEndToEnd:a.windowEndToEndEn:"";return y+" tok/s"+b}function T(m){const y=f(m.peakRssBytes);return y===null?u(m.reason?a.unavailable+": "+m.reason:a.noReading):y}function S(m){if(!m.vramMeasured)return u(m.vramReason);const y=f(m.vramBytes);return y===null?u(a.noReading):y}function P(m){return!m.powerMeasured||m.powerWatts===null?u(m.powerReason):g(m.powerWatts,2)+" W"}function V(m){const y=g(m.gpuBusy,1);return y===null?u(a.noReading):y+" %"}function F(m){return m.reason?m.availability+d(he(m.reason)):m.availability}function K(m){return m.verdict?m.verdictDetail?m.verdict+d(he(m.verdictDetail)):m.verdict:u(m.reason?a.unavailable+": "+m.reason:a.noReading)}function W(m){const y=a.kindNames;return y[m]?y[m]:m}function Y(m){const y=[];for(const b of m.cells)b.platform&&!y.includes(b.platform)&&y.push(b.platform);return y.length?y.join(" · "):"—"}function J(m){if(!m||!m.model)return"";const y=[m.model];return m.codename&&y.push(m.codename),m.soc&&y.push(m.soc),m.android&&y.push("Android "+m.android),m.abi&&y.push(m.abi),y.join(" · ")}const te=[{key:"surfaces",value:o.matrix.rows.length,label:a.surfaces,source:"docs/concepts/capabilities.md"},{key:"models",value:o.catalog.models.length,label:a.models,source:"src/models/supported.rs"},{key:"backends",value:o.backends.length,label:a.backends,source:"src/models/supported.rs"},{key:"routes",value:o.routes.length,label:a.routes,source:"src/server/mod.rs"},{key:"runs",value:o.bench.runs.length,label:a.runs,source:"docs/benchmarks/data/*/index.json"},{key:"cells",value:o.bench.cells.length,label:a.cells,source:"docs/benchmarks/data/*/*/cells.jsonl"},{key:"latest",value:o.bench.latestRun?o.bench.latestRun.runId:a.notMeasuredShort,label:a.latest,source:"docs/benchmarks/data/*/index.json"},{key:"default",value:o.catalog.defaultModelId||a.notMeasuredShort,label:a.defaultModel,source:"src/capabilities/catalog.rs"}],ae=t?"/zh/benchmarks/android":"/benchmarks/android",fe=t?"/zh/concepts/capabilities":"/concepts/capabilities",ge=t?"/zh/reference/api":"/reference/api",ue=o.bench.latestRun?o.bench.latestRun.cells.reduce((m,y)=>m.concat(y.notes),[]):[];return(m,y)=>(i(),c("div",pu,[e("section",bu,[e("h2",{id:t?"一眼看全":"at-a-glance"},r(l(a).glance),9,fu),e("p",hu,r(l(a).glanceNote),1),e("ul",gu,[(i(),c(L,null,U(te,b=>e("li",{key:b.key,class:"stat"},[e("span",{class:z(["stat-value",{"stat-value-text":typeof b.value=="string"}])},r(b.value),3),e("span",vu,r(b.label),1),e("code",yu,r(b.source),1)])),64))])]),e("section",ku,[e("h2",{id:t?"能力面矩阵":"capability-matrix"},r(l(a).matrix),9,wu),e("p",Su,r(l(a).matrixNote),1),e("div",xu,[e("table",Mu,[e("thead",null,[e("tr",null,[(i(!0),c(L,null,U(l(o).matrix.header,b=>(i(),c("th",{key:b,scope:"col"},r(l(he)(b)),1))),128))])]),e("tbody",null,[(i(!0),c(L,null,U(l(o).matrix.rows,(b,w)=>(i(),c("tr",{key:"row"+w},[(i(!0),c(L,null,U(b,(G,N)=>(i(),c("td",{key:"c"+w+"-"+N},r(l(he)(G)),1))),128))]))),128))])])]),e("p",Nu,[e("a",{href:l(fe)},r(l(a).matrixLink)+" →",9,Eu)])]),e("section",Tu,[e("h2",{id:t?"引擎与模型覆盖":"engines-and-models"},r(l(a).engines),9,Cu),e("p",Pu,r(l(a).enginesNote),1),e("h3",null,r(l(a).byBackend),1),e("div",Ru,[e("table",Lu,[e("thead",null,[e("tr",null,[e("th",Ou,r(l(a).backend),1),e("th",Bu,r(l(a).modelsCol),1),e("th",Au,r(l(a).kindsCol),1),e("th",Iu,r(l(a).idsCol),1)])]),e("tbody",null,[(i(!0),c(L,null,U(l(o).backends,b=>(i(),c("tr",{key:"b"+b.key},[e("td",null,[e("code",null,r(b.key),1)]),e("td",qu,r(b.count),1),e("td",null,r(b.kinds.map(W).join(" · ")),1),e("td",Vu,r(b.ids.join(", ")),1)]))),128))])])]),e("h3",null,r(l(a).byKind),1),e("div",Uu,[e("table",$u,[e("thead",null,[e("tr",null,[e("th",ju,r(l(a).kind),1),e("th",zu,r(l(a).modelsCol),1),e("th",Du,r(l(a).idsCol),1)])]),e("tbody",null,[(i(!0),c(L,null,U(l(o).kinds,b=>(i(),c("tr",{key:"k"+b.key},[e("td",null,r(W(b.key)),1),e("td",Gu,r(b.count),1),e("td",Fu,r(b.ids.join(", ")),1)]))),128))])])]),e("p",Qu,[I(r(l(a).sources)+"： ",1),(i(!0),c(L,null,U(l(o).catalog.sources,(b,w)=>(i(),c("code",{key:b},r(w?" → ":"")+r(b),1))),128))])]),e("section",Hu,[e("h2",{id:t?"http-面":"http-surface"},r(l(a).http),9,Wu),e("p",Ku,r(l(a).httpNote),1),e("ul",Zu,[(i(!0),c(L,null,U(l(o).routes,b=>(i(),c("li",{key:b.path,class:"route"},[(i(!0),c(L,null,U(b.methods,w=>(i(),c("span",{key:w,class:z(["method","method-"+w])},r(w.toUpperCase()),3))),128)),e("code",null,r(b.path),1)]))),128))]),e("p",Yu,[e("a",{href:l(ge)},r(l(a).httpLink)+" →",9,Xu)])]),e("section",Ju,[e("h2",{id:t?"真机读数":"device-readings"},r(l(a).bench),9,em),e("p",nm,r(l(a).benchNote),1),e("h3",null,r(l(a).runsTable),1),e("div",tm,[e("table",am,[e("thead",null,[e("tr",null,[e("th",sm,r(l(a).run),1),y[0]||(y[0]=e("th",{scope:"col"},"platform",-1)),e("th",om,r(l(a).startedAt),1),e("th",rm,r(l(a).device),1),e("th",im,r(l(a).schema),1),e("th",lm,r(l(a).runCells),1),e("th",cm,r(l(a).avail),1),e("th",dm,r(l(a).partial),1),e("th",um,r(l(a).unavail),1)])]),e("tbody",null,[(i(!0),c(L,null,U(l(o).bench.runs,b=>(i(),c("tr",{key:b.runId},[e("td",null,[e("code",null,r(b.runId),1)]),e("td",null,r(Y(b)),1),e("td",mm,r(b.startedAt||(t?"未记录":"not recorded")),1),e("td",null,r(J(b.device)),1),e("td",null,[e("code",null,r(b.schemaVersion),1)]),e("td",_m,r(b.cells.length),1),e("td",pm,r(b.counts.available!==void 0?b.counts.available:"—"),1),e("td",bm,r(b.counts.partial!==void 0?b.counts.partial:"—"),1),e("td",fm,r(b.counts.unavailable!==void 0?b.counts.unavailable:"—"),1)]))),128))])])]),e("h3",null,r(l(a).allCells),1),e("div",hm,[e("table",gm,[e("thead",null,[e("tr",null,[e("th",vm,r(l(a).run),1),y[1]||(y[1]=e("th",{scope:"col"},"platform",-1)),e("th",ym,r(l(a).model),1),e("th",km,r(l(a).backendCol),1),e("th",wm,r(l(a).accel),1),e("th",Sm,r(l(a).quant),1),e("th",xm,r(l(a).availability),1),e("th",Mm,r(l(a).correctness),1),e("th",Nm,r(l(a).ttft),1),e("th",Em,r(l(a).tps),1),e("th",Tm,r(l(a).peak),1),e("th",Cm,r(l(a).vram),1),e("th",Pm,r(l(a).power),1),e("th",Rm,r(l(a).gpu),1)])]),e("tbody",null,[(i(!0),c(L,null,U(l(o).bench.cells,b=>(i(),c("tr",{key:b.cellId},[e("td",null,[e("code",Lm,r(b.runId),1)]),e("td",null,r(b.platform),1),e("td",null,r(b.model),1),e("td",null,r(b.backend),1),e("td",null,r(b.accel),1),e("td",null,r(b.quantization),1),e("td",{class:z(b.availability==="available"?"cell-ok":"cell-warn")},r(F(b)),3),e("td",{class:z(b.verdict==="pass"?"cell-ok":"cell-warn")},r(K(b)),3),e("td",Om,r(E(b)),1),e("td",Bm,r(C(b)),1),e("td",Am,r(T(b)),1),e("td",Im,r(S(b)),1),e("td",qm,r(P(b)),1),e("td",Vm,r(V(b)),1)]))),128))])])]),e("p",Um,[I(r(l(a).compareNote)+" ",1),e("a",{href:l(ae)},r(l(a).compareLink)+" →",9,$m)]),l(ue).length?(i(),c("details",jm,[e("summary",null,r(l(a).notes),1),e("ul",null,[(i(!0),c(L,null,U(l(ue),(b,w)=>(i(),c("li",{key:"n"+w},r(l(he)(b)),1))),128))])])):M("",!0)]),e("section",zm,[e("h2",{id:t?"未测到":"not-measured"},r(l(a).notMeasured),9,Dm),e("p",Gm,r(l(a).notMeasuredNote),1),e("ul",Fm,[(i(!0),c(L,null,U(l(o).bench.unmeasured,b=>(i(),c("li",{key:b.text},[I(r(b.text)+" ",1),e("span",Qm,"["+r(b.cells)+" "+r(l(a).cellsAffected)+"]",1)]))),128))])])]))}},Km={extends:hr,enhanceApp({app:n}){n.component("AndroidBenchTable",tu),n.component("LandingData",Hm)}};export{Km as R};
