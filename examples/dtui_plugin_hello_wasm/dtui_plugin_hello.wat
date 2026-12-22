(module
  (memory (export "memory") 1)
  
  ;; Data section with the string "plugin-abi-v0:wasm-hello"
  (data (i32.const 0) "plugin-abi-v0:wasm-hello")
  
  ;; Export the function that returns pointer to string
  (func (export "dtui_plugin_hello") (result i32)
    (i32.const 0))
  
  ;; Export the length function
  (func (export "dtui_plugin_hello_len") (result i32)
    (i32.const 24))

  ;; Export the add function
  (func (export "dtui_plugin_add") (param i32 i32) (result i32)
    (i32.add (local.get 0) (local.get 1))))
