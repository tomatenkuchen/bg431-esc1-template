# BG431-ESC1 template

the BG431-ESC1 is a low voltage motor control board sold by ST Microelectronics with
a significant bang-for-buck ratio and a nice form factor.

To keep myself from reinventing the wheel on this board since I tend to use it a lot
I create a template project implementing usual inverter technology like
- [ ] current sensing
- [ ] power output via TIM1 PWM
- [ ] HALL input
- [ ] CAN Interface
 
## build

### install tools

this is an embedded project, so your target architecture will likely differ from your host's.

```bash
# install tools
rustup component add thumbv7em-none-eabihf llvm-tools rust-analyzer clippy
```

### build project

for checking, compiling, linking, programming and tapping into logs use

```bash 
cargo run --release
```

there might be a ROM space issue with compiling with debug info. since this is a motor control
application you'll more likely wreck your build by debugging step by step anyways, so please
rely on logs and debug/test your implementation in a seperate library.

if you just want to see compiler drama use

```bash
cargo check
```

it's faster than the entire round trip