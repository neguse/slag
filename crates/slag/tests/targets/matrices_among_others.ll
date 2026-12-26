target datalayout = "e-m:e-p:32:32-i1:32-i8:8-i16:16-i32:32-i64:64-f16:16-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.ByteAddressBuffer = type { i32 }
%struct.RWByteAddressBuffer = type { i32 }
%dx.types.ResBind = type { i32, i32, i32, i8 }
%dx.types.Handle = type { i8* }
%dx.types.ResourceProperties = type { i32, i32 }
%dx.types.LinAlgMatrixC8M8N8U2S1 = type { i8* }
%dx.types.LinAlgMatrixC9M8N8U2S1 = type { i8* }

@words = addrspace(3) global [256 x i32] undef, align 4
@halves = addrspace(3) global [256 x half] undef, align 2

; Function Attrs: nounwind readnone
declare i32 @dx.op.groupId.i32(i32, i32) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.createHandleFromBinding(i32, %dx.types.ResBind, i32, i1) #0

; Function Attrs: nounwind readnone
declare %dx.types.Handle @dx.op.annotateHandle(i32, %dx.types.Handle, %dx.types.ResourceProperties) #0

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC8M8N8U2S1 @dx.op.linAlgMatrixLoadFromDescriptor.mC8M8N8U2S1(i32, %dx.types.Handle, i32, i32, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.linAlgMatrixStoreToMemory.mC8M8N8U2S1.(i32, %dx.types.LinAlgMatrixC8M8N8U2S1, i32 addrspace(3)*, i32, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.linAlgMatrixStoreToMemory.mC8M8N8U2S1.(i32, %dx.types.LinAlgMatrixC8M8N8U2S1, half addrspace(3)*, i32, i32, i32) #1

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgMatrixLoadFromDescriptor.mC9M8N8U2S1(i32, %dx.types.Handle, i32, i32, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.linAlgMatrixStoreToMemory.mC9M8N8U2S1.(i32, %dx.types.LinAlgMatrixC9M8N8U2S1, i32 addrspace(3)*, i32, i32, i32) #1

; Function Attrs: noduplicate nounwind
declare void @dx.op.barrier(i32, i32) #2

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC8M8N8U2S1 @dx.op.linAlgMatrixLoadFromMemory.mC8M8N8U2S1.(i32, i32 addrspace(3)*, i32, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.linAlgMatrixStoreToDescriptor.mC8M8N8U2S1(i32, %dx.types.LinAlgMatrixC8M8N8U2S1, %dx.types.Handle, i32, i32, i32, i32) #1

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC8M8N8U2S1 @dx.op.linAlgMatrixLoadFromMemory.mC8M8N8U2S1.(i32, half addrspace(3)*, i32, i32, i32) #1

; Function Attrs: nounwind
declare %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgMatrixLoadFromMemory.mC9M8N8U2S1.(i32, i32 addrspace(3)*, i32, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.linAlgMatrixStoreToDescriptor.mC9M8N8U2S1(i32, %dx.types.LinAlgMatrixC9M8N8U2S1, %dx.types.Handle, i32, i32, i32, i32) #1

define void @run() {
  %1 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 0, i32 0, i32 0, i8 0 }, i32 0, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %1, %dx.types.ResourceProperties { i32 11, i32 0 })  ; AnnotateHandle(res,props)
  %3 = call %dx.types.Handle @dx.op.createHandleFromBinding(i32 217, %dx.types.ResBind { i32 0, i32 0, i32 0, i8 1 }, i32 0, i1 false)  ; CreateHandleFromBinding(bind,index,nonUniformIndex)
  %4 = call %dx.types.Handle @dx.op.annotateHandle(i32 216, %dx.types.Handle %3, %dx.types.ResourceProperties { i32 4107, i32 0 })  ; AnnotateHandle(res,props)
  %5 = call i32 @dx.op.groupId.i32(i32 94, i32 0)  ; GroupId(component)
  %6 = call i32 @dx.op.groupId.i32(i32 94, i32 1)  ; GroupId(component)
  %7 = call %dx.types.LinAlgMatrixC8M8N8U2S1 @dx.op.linAlgMatrixLoadFromDescriptor.mC8M8N8U2S1(i32 325, %dx.types.Handle %2, i32 0, i32 32, i32 0, i32 16)  ; LinAlgMatrixLoadFromDescriptor(handle,offset,stride,layout,align)
  %8 = getelementptr [256 x i32], [256 x i32] addrspace(3)* @words, i32 0, i32 0
  call void @dx.op.linAlgMatrixStoreToMemory.mC8M8N8U2S1.(i32 332, %dx.types.LinAlgMatrixC8M8N8U2S1 %7, i32 addrspace(3)* %8, i32 64, i32 8, i32 0)  ; LinAlgMatrixStoreToMemory(matrix,memory,offset,stride,layout)
  %9 = mul i32 %5, 64
  %10 = mul i32 %6, 2
  call void @dx.op.linAlgMatrixStoreToMemory.mC8M8N8U2S1.(i32 332, %dx.types.LinAlgMatrixC8M8N8U2S1 %7, i32 addrspace(3)* %8, i32 %9, i32 %10, i32 0)  ; LinAlgMatrixStoreToMemory(matrix,memory,offset,stride,layout)
  %11 = getelementptr [256 x half], [256 x half] addrspace(3)* @halves, i32 0, i32 0
  call void @dx.op.linAlgMatrixStoreToMemory.mC8M8N8U2S1.(i32 332, %dx.types.LinAlgMatrixC8M8N8U2S1 %7, half addrspace(3)* %11, i32 64, i32 8, i32 0)  ; LinAlgMatrixStoreToMemory(matrix,memory,offset,stride,layout)
  %12 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgMatrixLoadFromDescriptor.mC9M8N8U2S1(i32 325, %dx.types.Handle %2, i32 1024, i32 128, i32 1, i32 16)  ; LinAlgMatrixLoadFromDescriptor(handle,offset,stride,layout,align)
  call void @dx.op.linAlgMatrixStoreToMemory.mC9M8N8U2S1.(i32 332, %dx.types.LinAlgMatrixC9M8N8U2S1 %12, i32 addrspace(3)* %8, i32 128, i32 8, i32 1)  ; LinAlgMatrixStoreToMemory(matrix,memory,offset,stride,layout)
  call void @dx.op.barrier(i32 80, i32 9)  ; Barrier(barrierMode)
  %13 = call %dx.types.LinAlgMatrixC8M8N8U2S1 @dx.op.linAlgMatrixLoadFromMemory.mC8M8N8U2S1.(i32 326, i32 addrspace(3)* %8, i32 64, i32 8, i32 0)  ; LinAlgMatrixLoadFromMemory(memory,offset,stride,layout)
  call void @dx.op.linAlgMatrixStoreToDescriptor.mC8M8N8U2S1(i32 331, %dx.types.LinAlgMatrixC8M8N8U2S1 %13, %dx.types.Handle %4, i32 0, i32 32, i32 0, i32 16)  ; LinAlgMatrixStoreToDescriptor(matrix,handle,offset,stride,layout,align)
  %14 = call %dx.types.LinAlgMatrixC8M8N8U2S1 @dx.op.linAlgMatrixLoadFromMemory.mC8M8N8U2S1.(i32 326, half addrspace(3)* %11, i32 64, i32 8, i32 0)  ; LinAlgMatrixLoadFromMemory(memory,offset,stride,layout)
  call void @dx.op.linAlgMatrixStoreToDescriptor.mC8M8N8U2S1(i32 331, %dx.types.LinAlgMatrixC8M8N8U2S1 %14, %dx.types.Handle %4, i32 512, i32 32, i32 0, i32 16)  ; LinAlgMatrixStoreToDescriptor(matrix,handle,offset,stride,layout,align)
  %15 = call %dx.types.LinAlgMatrixC9M8N8U2S1 @dx.op.linAlgMatrixLoadFromMemory.mC9M8N8U2S1.(i32 326, i32 addrspace(3)* %8, i32 128, i32 8, i32 1)  ; LinAlgMatrixLoadFromMemory(memory,offset,stride,layout)
  call void @dx.op.linAlgMatrixStoreToDescriptor.mC9M8N8U2S1(i32 331, %dx.types.LinAlgMatrixC9M8N8U2S1 %15, %dx.types.Handle %4, i32 2048, i32 128, i32 1, i32 16)  ; LinAlgMatrixStoreToDescriptor(matrix,handle,offset,stride,layout,align)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind }
attributes #2 = { noduplicate nounwind }

!dx.targetTypes = !{!0, !1}
!llvm.ident = !{!2}
!dx.version = !{!3}
!dx.valver = !{!3}
!dx.shaderModel = !{!4}
!dx.resources = !{!5}
!dx.entryPoints = !{!10}

!0 = !{%dx.types.LinAlgMatrixC8M8N8U2S1 undef, i32 8, i32 8, i32 8, i32 2, i32 1}
!1 = !{%dx.types.LinAlgMatrixC9M8N8U2S1 undef, i32 9, i32 8, i32 8, i32 2, i32 1}
!2 = !{!"slag"}
!3 = !{i32 1, i32 10}
!4 = !{!"cs", i32 6, i32 10}
!5 = !{!6, !8, null, null}
!6 = !{!7}
!7 = !{i32 0, %struct.ByteAddressBuffer* undef, !"given", i32 0, i32 0, i32 1, i32 11, i32 0, null}
!8 = !{!9}
!9 = !{i32 0, %struct.RWByteAddressBuffer* undef, !"found", i32 0, i32 0, i32 1, i32 11, i1 false, i1 false, i1 false, null}
!10 = !{void ()* @run, !"run", null, !5, !11}
!11 = !{i32 0, i64 2207621578768, i32 4, !12}
!12 = !{i32 32, i32 1, i32 1}
